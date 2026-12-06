//! Reads an Anki collection SQLite file (old JSON schema 11 or new
//! table-based schema 15+ with protobuf blobs) into plain structs.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use serde_json::Value as Json;

use crate::error::{Error, Result};
use crate::model::*;
use crate::proto::Message;

pub fn open_anki_db(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    // Newer collections declare columns with this custom collation.
    conn.create_collation("unicase", |a: &str, b: &str| {
        a.to_lowercase().cmp(&b.to_lowercase())
    })?;
    Ok(conn)
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "select count(*) from sqlite_master where type='table' and name=?",
            [name],
            |r| r.get::<_, i64>(0),
        )?
        > 0)
}

pub fn read_collection(path: &Path) -> Result<AnkiCollection> {
    let conn = open_anki_db(path)?;
    let (crt, schema, conf, models, decks, dconf): (i64, i64, String, String, String, String) =
        conn.query_row("select crt, ver, conf, models, decks, dconf from col", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })?;

    let mut col = AnkiCollection { crt, schema, ..Default::default() };

    if table_exists(&conn, "notetypes")? && !models_present(&models) {
        col.notetypes = read_notetypes_tables(&conn)?;
        col.decks = read_decks_table(&conn)?;
        col.deck_configs = read_deck_config_table(&conn)?;
        col.fsrs_enabled = read_config_bool(&conn, "fsrs")?;
    } else {
        col.notetypes = parse_legacy_models(&models)?;
        col.decks = parse_legacy_decks(&decks)?;
        col.deck_configs = parse_legacy_dconf(&dconf)?;
        col.fsrs_enabled = serde_json::from_str::<Json>(&conf)
            .ok()
            .and_then(|c| c.get("fsrs").and_then(Json::as_bool))
            .unwrap_or(false);
    }

    col.notes = conn
        .prepare("select id, guid, mid, mod, tags, flds from notes")?
        .query_map([], |r| {
            Ok(Note {
                id: r.get(0)?,
                guid: r.get(1)?,
                notetype_id: r.get(2)?,
                mtime: r.get(3)?,
                tags: r.get::<_, String>(4)?.trim().to_string(),
                fields: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    col.cards = conn
        .prepare(
            "select id, nid, did, ord, mod, type, queue, due, ivl, factor, reps, lapses, left, odue, odid, flags, data from cards",
        )?
        .query_map([], |r| {
            Ok(Card {
                id: r.get(0)?,
                note_id: r.get(1)?,
                deck_id: r.get(2)?,
                ord: r.get(3)?,
                mtime: r.get(4)?,
                ctype: r.get(5)?,
                queue: r.get(6)?,
                due: r.get(7)?,
                ivl: r.get(8)?,
                factor: r.get(9)?,
                reps: r.get(10)?,
                lapses: r.get(11)?,
                left: r.get(12)?,
                odue: r.get(13)?,
                odid: r.get(14)?,
                flags: r.get(15)?,
                data: r.get(16)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    col.revlog = conn
        .prepare("select id, cid, ease, ivl, lastIvl, factor, time, type from revlog")?
        .query_map([], |r| {
            Ok(Revlog {
                id: r.get(0)?,
                card_id: r.get(1)?,
                ease: r.get(2)?,
                ivl: r.get(3)?,
                last_ivl: r.get(4)?,
                factor: r.get(5)?,
                time: r.get(6)?,
                rtype: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    Ok(col)
}

fn models_present(models: &str) -> bool {
    let t = models.trim();
    !(t.is_empty() || t == "{}")
}

// ---------- legacy JSON schema ----------

fn jstr(v: &Json, k: &str) -> String {
    v.get(k).and_then(Json::as_str).unwrap_or_default().to_string()
}
fn jint(v: &Json, k: &str) -> i64 {
    v.get(k)
        .and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)).or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0)
}
fn jfloats(v: Option<&Json>) -> Vec<f32> {
    v.and_then(Json::as_array)
        .map(|a| a.iter().filter_map(Json::as_f64).map(|f| f as f32).collect())
        .unwrap_or_default()
}

fn parse_legacy_models(s: &str) -> Result<Vec<Notetype>> {
    let map: HashMap<String, Json> = serde_json::from_str(s)?;
    let mut out = Vec::new();
    for m in map.values() {
        let mut fields: Vec<(i64, String)> = m["flds"]
            .as_array()
            .map(|a| a.iter().map(|f| (jint(f, "ord"), jstr(f, "name"))).collect())
            .unwrap_or_default();
        fields.sort_by_key(|f| f.0);
        let mut templates: Vec<(i64, Template)> = m["tmpls"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|t| {
                        (
                            jint(t, "ord"),
                            Template { name: jstr(t, "name"), qfmt: jstr(t, "qfmt"), afmt: jstr(t, "afmt") },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        templates.sort_by_key(|t| t.0);
        out.push(Notetype {
            id: jint(m, "id"),
            name: jstr(m, "name"),
            kind: if jint(m, "type") == 1 { NotetypeKind::Cloze } else { NotetypeKind::Normal },
            css: jstr(m, "css"),
            sort_field: jint(m, "sortf") as u32,
            fields: fields.into_iter().map(|f| f.1).collect(),
            templates: templates.into_iter().map(|t| t.1).collect(),
            latex_pre: jstr(m, "latexPre"),
            latex_post: jstr(m, "latexPost"),
        });
    }
    Ok(out)
}

fn parse_legacy_decks(s: &str) -> Result<Vec<Deck>> {
    let map: HashMap<String, Json> = serde_json::from_str(s)?;
    Ok(map
        .values()
        .map(|d| Deck {
            id: jint(d, "id"),
            name: jstr(d, "name"),
            config_id: jint(d, "conf").max(1),
            description: jstr(d, "desc"),
            filtered: jint(d, "dyn") != 0,
        })
        .collect())
}

fn parse_legacy_dconf(s: &str) -> Result<Vec<DeckConfig>> {
    let map: HashMap<String, Json> = serde_json::from_str(s)?;
    let mut out = Vec::new();
    for c in map.values() {
        let def = DeckConfig::default();
        let new = &c["new"];
        let rev = &c["rev"];
        let lapse = &c["lapse"];
        let mut params = jfloats(c.get("fsrsParams6"));
        if params.is_empty() {
            params = jfloats(c.get("fsrsParams5"));
        }
        if params.is_empty() {
            params = jfloats(c.get("fsrsWeights"));
        }
        let ints = jfloats(new.get("ints"));
        out.push(DeckConfig {
            id: jint(c, "id"),
            name: jstr(c, "name"),
            new_per_day: new.get("perDay").and_then(Json::as_u64).unwrap_or(20) as u32,
            reviews_per_day: rev.get("perDay").and_then(Json::as_u64).unwrap_or(200) as u32,
            learn_steps: {
                let v = jfloats(new.get("delays"));
                if v.is_empty() { def.learn_steps.clone() } else { v }
            },
            relearn_steps: jfloats(lapse.get("delays")),
            max_interval: rev.get("maxIvl").and_then(Json::as_u64).unwrap_or(36500) as u32,
            desired_retention: c.get("desiredRetention").and_then(Json::as_f64).unwrap_or(0.9) as f32,
            fsrs_params: params,
            graduating_interval_good: ints.first().copied().unwrap_or(1.0) as u32,
            graduating_interval_easy: ints.get(1).copied().unwrap_or(4.0) as u32,
            autoplay: c.get("autoplay").and_then(Json::as_bool).unwrap_or(true),
        });
    }
    Ok(out)
}

// ---------- new table schema ----------

fn read_notetypes_tables(conn: &Connection) -> Result<Vec<Notetype>> {
    let mut fields: HashMap<i64, Vec<(u32, String)>> = HashMap::new();
    for row in conn
        .prepare("select ntid, ord, name from fields")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?)))?
    {
        let (nt, ord, name) = row?;
        fields.entry(nt).or_default().push((ord, name));
    }
    let mut templates: HashMap<i64, Vec<(u32, Template)>> = HashMap::new();
    for row in conn
        .prepare("select ntid, ord, name, config from templates")?
        .query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?, r.get::<_, Vec<u8>>(3)?))
        })?
    {
        let (nt, ord, name, cfg) = row?;
        let m = Message::parse(&cfg)?;
        templates
            .entry(nt)
            .or_default()
            .push((ord, Template { name, qfmt: m.string(1), afmt: m.string(2) }));
    }

    let mut out = Vec::new();
    for row in conn
        .prepare("select id, name, config from notetypes")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))?
    {
        let (id, name, cfg) = row?;
        let m = Message::parse(&cfg)?;
        let mut f = fields.remove(&id).unwrap_or_default();
        f.sort_by_key(|x| x.0);
        let mut t = templates.remove(&id).unwrap_or_default();
        t.sort_by_key(|x| x.0);
        out.push(Notetype {
            id,
            name,
            kind: if m.uint(1) == 1 { NotetypeKind::Cloze } else { NotetypeKind::Normal },
            css: m.string(3),
            sort_field: m.uint(2) as u32,
            fields: f.into_iter().map(|x| x.1).collect(),
            templates: t.into_iter().map(|x| x.1).collect(),
            latex_pre: m.string(5),
            latex_post: m.string(6),
        });
    }
    Ok(out)
}

fn read_decks_table(conn: &Connection) -> Result<Vec<Deck>> {
    let mut out = Vec::new();
    for row in conn
        .prepare("select id, name, kind from decks")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))?
    {
        let (id, name, kind) = row?;
        let k = Message::parse(&kind)?;
        let (config_id, description, filtered) = match k.message(1)? {
            Some(normal) => (normal.int(1).max(1), normal.string(4), false),
            None => (1, String::new(), true),
        };
        out.push(Deck { id, name: name.replace('\x1f', "::"), config_id, description, filtered });
    }
    Ok(out)
}

fn read_deck_config_table(conn: &Connection) -> Result<Vec<DeckConfig>> {
    let mut out = Vec::new();
    for row in conn
        .prepare("select id, name, config from deck_config")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)))?
    {
        let (id, name, cfg) = row?;
        let m = Message::parse(&cfg)?;
        let mut params = m.floats(6);
        if params.is_empty() {
            params = m.floats(5);
        }
        if params.is_empty() {
            params = m.floats(3);
        }
        let dr = m.float(37);
        out.push(DeckConfig {
            id,
            name,
            new_per_day: m.uint(9) as u32,
            reviews_per_day: m.uint(10) as u32,
            learn_steps: m.floats(1),
            relearn_steps: m.floats(2),
            max_interval: match m.uint(16) { 0 => 36500, v => v as u32 },
            desired_retention: if dr > 0.0 { dr } else { 0.9 },
            fsrs_params: params,
            graduating_interval_good: m.uint(18).max(1) as u32,
            graduating_interval_easy: m.uint(19).max(1) as u32,
            autoplay: !m.bool(23),
        });
    }
    Ok(out)
}

fn read_config_bool(conn: &Connection, key: &str) -> Result<bool> {
    let v: Option<Vec<u8>> = conn
        .query_row("select val from config where KEY = ?", [key], |r| r.get(0))
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(Error::Db(e)),
        })?;
    Ok(v.and_then(|b| serde_json::from_slice::<Json>(&b).ok())
        .and_then(|j| j.as_bool())
        .unwrap_or(false))
}
