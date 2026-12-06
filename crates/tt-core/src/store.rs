//! TicoTico's own collection: an SQLite database plus a media folder.
//!
//! Scheduling columns follow Anki's meanings so imported progress keeps
//! working, with one difference: review/day-learning `due` values are
//! absolute day numbers (see [`day_number`]), not days since collection
//! creation.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{Local, TimeZone};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{Error, Result};
use crate::fsrs::{Fsrs, MemoryState};
use crate::model::*;
use crate::package::Package;
use crate::reader::read_collection;
use crate::template::{cloze_numbers, question_nonempty, render_card, AvTag, RenderContext};

/// Hour of the day (local time) when "today" rolls over.
pub const ROLLOVER_HOUR: i64 = 4;
/// Learning cards due within this many seconds are shown right away.
pub const LEARN_AHEAD_SECS: i64 = 20 * 60;

const SCHEMA: &str = r#"
create table if not exists meta (key text primary key, val text not null);
create table if not exists notetypes (
  id integer primary key, name text not null, kind text not null, css text not null,
  sort_field integer not null, fields text not null, templates text not null,
  latex_pre text not null default '', latex_post text not null default '', mtime integer not null
);
create table if not exists deck_configs (id integer primary key, name text not null, json text not null);
create table if not exists decks (
  id integer primary key, name text not null unique, config_id integer not null, description text not null default ''
);
create table if not exists notes (
  id integer primary key, guid text not null unique, notetype_id integer not null,
  mtime integer not null, tags text not null, fields text not null
);
create table if not exists cards (
  id integer primary key, note_id integer not null, deck_id integer not null, ord integer not null,
  mtime integer not null, ctype integer not null, queue integer not null, due integer not null,
  ivl integer not null, factor integer not null, reps integer not null, lapses integer not null,
  left integer not null, flags integer not null default 0,
  stability real, difficulty real, last_review integer
);
create index if not exists ix_cards_nid on cards(note_id);
create index if not exists ix_cards_sched on cards(deck_id, queue, due);
create table if not exists revlog (
  id integer primary key, card_id integer not null, ease integer not null, ivl integer not null,
  last_ivl integer not null, factor integer not null, time integer not null, rtype integer not null
);
create index if not exists ix_revlog_cid on revlog(card_id);
create table if not exists daily (
  day integer not null, deck_id integer not null, new_done integer not null default 0,
  rev_done integer not null default 0, primary key (day, deck_id)
);
"#;

pub fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Day number for a unix timestamp, rolling over at ROLLOVER_HOUR local time.
pub fn day_number(ts: i64) -> i64 {
    let local = Local.timestamp_opt(ts, 0).single().unwrap_or_else(Local::now);
    let shifted = local.naive_local() - chrono::Duration::hours(ROLLOVER_HOUR);
    shifted.and_utc().timestamp().div_euclid(86_400)
}

pub fn today() -> i64 {
    day_number(now_secs())
}

#[derive(Debug, Default, Serialize)]
pub struct ImportSummary {
    pub notes_added: usize,
    pub notes_updated: usize,
    pub notes_skipped: usize,
    pub cards_added: usize,
    pub media_added: usize,
    pub decks: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeckNode {
    pub id: i64,
    pub name: String,
    pub full_name: String,
    pub new_count: u32,
    pub learn_count: u32,
    pub review_count: u32,
    pub total_cards: u32,
    pub children: Vec<DeckNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardView {
    pub card_id: i64,
    pub note_id: i64,
    pub question: String,
    pub answer: String,
    pub question_av: Vec<AvTag>,
    pub answer_av: Vec<AvTag>,
    pub css: String,
    pub ord: u32,
    pub deck_name: String,
    pub autoplay: bool,
    /// Labels for Again/Hard/Good/Easy ("1 min", "3 dias"…).
    pub intervals: [String; 4],
    pub queue: i8,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudyCounts {
    pub new_count: u32,
    pub learn_count: u32,
    pub review_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct HomeStats {
    /// Consecutive days with at least one review, ending today or yesterday.
    pub streak: u32,
    pub reviewed_today: u32,
    pub total_cards: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct NotetypeInfo {
    pub id: i64,
    pub name: String,
    pub kind: NotetypeKind,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct SchedCard {
    id: i64,
    deck_id: i64,
    ctype: i8,
    queue: i8,
    due: i64,
    ivl: i64,
    factor: i64,
    reps: i64,
    lapses: i64,
    left: i64,
    stability: Option<f32>,
    difficulty: Option<f32>,
    last_review: Option<i64>,
}

#[derive(Debug, Clone)]
struct Outcome {
    ctype: i8,
    queue: i8,
    due: i64,
    ivl: i64,
    left: i64,
    lapses: i64,
    memory: MemoryState,
    /// For the revlog: positive days or negative seconds.
    log_ivl: i64,
    rtype: i64,
}

pub struct Store {
    conn: Connection,
    media_dir: PathBuf,
}

impl Store {
    /// Opens (creating if needed) a collection inside `dir`.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir.join("media"))?;
        let conn = Connection::open(dir.join("collection.db"))?;
        conn.pragma_update(None, "journal_mode", "wal")?;
        conn.pragma_update(None, "foreign_keys", "off")?;
        conn.execute_batch(SCHEMA)?;
        let store = Store { conn, media_dir: dir.join("media") };
        store.ensure_defaults()?;
        Ok(store)
    }

    pub fn media_dir(&self) -> &Path {
        &self.media_dir
    }

    fn ensure_defaults(&self) -> Result<()> {
        let n: i64 = self.conn.query_row("select count(*) from deck_configs", [], |r| r.get(0))?;
        if n == 0 {
            self.put_deck_config(&DeckConfig::default())?;
        }
        let n: i64 = self.conn.query_row("select count(*) from notetypes", [], |r| r.get(0))?;
        if n == 0 {
            for nt in crate::stock::stock_notetypes() {
                self.put_notetype(&nt)?;
            }
        }
        Ok(())
    }

    fn put_deck_config(&self, c: &DeckConfig) -> Result<()> {
        put_deck_config(&self.conn, c)
    }
}

fn put_deck_config(conn: &Connection, c: &DeckConfig) -> Result<()> {
        conn.execute(
            "insert or replace into deck_configs (id, name, json) values (?, ?, ?)",
            params![c.id, c.name, serde_json::to_string(c)?],
        )?;
        Ok(())
}

fn put_notetype(conn: &Connection, nt: &Notetype) -> Result<()> {
        conn.execute(
            "insert or replace into notetypes (id, name, kind, css, sort_field, fields, templates, latex_pre, latex_post, mtime)
             values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                nt.id,
                nt.name,
                serde_json::to_string(&nt.kind)?,
                nt.css,
                nt.sort_field,
                serde_json::to_string(&nt.fields)?,
                serde_json::to_string(&nt.templates)?,
                nt.latex_pre,
                nt.latex_post,
                now_secs()
            ],
        )?;
        Ok(())
}

fn get_notetype(conn: &Connection, id: i64) -> Result<Notetype> {
        conn
            .query_row(
                "select id, name, kind, css, sort_field, fields, templates, latex_pre, latex_post from notetypes where id = ?",
                [id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, u32>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                    ))
                },
            )
            .optional()?
            .map(|(id, name, kind, css, sort_field, fields, templates, latex_pre, latex_post)| {
                Ok(Notetype {
                    id,
                    name,
                    kind: serde_json::from_str(&kind)?,
                    css,
                    sort_field,
                    fields: serde_json::from_str(&fields)?,
                    templates: serde_json::from_str(&templates)?,
                    latex_pre,
                    latex_post,
                })
            })
            .ok_or_else(|| Error::Other(format!("tipo de nota {id} não existe")))?
}

impl Store {
    fn put_notetype(&self, nt: &Notetype) -> Result<()> {
        put_notetype(&self.conn, nt)
    }

    pub fn notetype(&self, id: i64) -> Result<Notetype> {
        get_notetype(&self.conn, id)
    }

    pub fn notetypes(&self) -> Result<Vec<NotetypeInfo>> {
        let ids: Vec<i64> = self
            .conn
            .prepare("select id from notetypes order by name")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        ids.into_iter()
            .map(|id| {
                let nt = self.notetype(id)?;
                Ok(NotetypeInfo { id, name: nt.name, kind: nt.kind, fields: nt.fields })
            })
            .collect()
    }

    pub fn deck_config_for(&self, deck_id: i64) -> Result<DeckConfig> {
        let json: Option<String> = self
            .conn
            .query_row(
                "select c.json from decks d join deck_configs c on c.id = d.config_id where d.id = ?",
                [deck_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(match json {
            Some(j) => serde_json::from_str(&j)?,
            None => DeckConfig::default(),
        })
    }

    pub fn update_deck_config(&self, deck_id: i64, mut cfg: DeckConfig) -> Result<()> {
        let cid: i64 = self.conn.query_row("select config_id from decks where id = ?", [deck_id], |r| r.get(0))?;
        cfg.id = cid;
        self.put_deck_config(&cfg)
    }

    /// Creates the deck (and its parents) if needed and returns its id.
    pub fn get_or_create_deck(&self, name: &str, config_id: i64) -> Result<i64> {
        get_or_create_deck(&self.conn, name, config_id)
    }

    pub fn rename_deck(&self, deck_id: i64, new_name: &str) -> Result<()> {
        let old: String = self.conn.query_row("select name from decks where id = ?", [deck_id], |r| r.get(0))?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "update decks set name = ? || substr(name, ?) where name = ? or name like ? escape '\\'",
            params![new_name, old.len() as i64 + 1, old, format!("{}::%", old.replace('%', "\\%").replace('_', "\\_"))],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_deck(&self, deck_id: i64) -> Result<()> {
        let ids = self.subtree_ids(deck_id)?;
        let tx = self.conn.unchecked_transaction()?;
        for id in &ids {
            tx.execute("delete from cards where deck_id = ?", [id])?;
            tx.execute("delete from decks where id = ?", [id])?;
        }
        tx.execute("delete from notes where id not in (select note_id from cards)", [])?;
        tx.commit()?;
        Ok(())
    }

    fn next_id(&self, table: &str) -> Result<i64> {
        next_id(&self.conn, table)
    }
}

fn next_id(conn: &Connection, table: &str) -> Result<i64> {
        let max: Option<i64> = conn.query_row(&format!("select max(id) from {table}"), [], |r| r.get(0))?;
        let ms = chrono::Utc::now().timestamp_millis();
        Ok(max.map(|m| (m + 1).max(ms)).unwrap_or(ms))
}

fn get_or_create_deck(conn: &Connection, name: &str, config_id: i64) -> Result<i64> {
    let name = name.trim().trim_matches(':').to_string();
    if name.is_empty() {
        return Err(Error::Other("nome de baralho vazio".into()));
    }
    if let Some((parent, _)) = name.rsplit_once("::") {
        get_or_create_deck(conn, parent, config_id)?;
    }
    if let Some(id) = conn.query_row("select id from decks where name = ? collate nocase", [&name], |r| r.get(0)).optional()? {
        return Ok(id);
    }
    let id = next_id(conn, "decks")?;
    conn.execute("insert into decks (id, name, config_id) values (?, ?, ?)", params![id, name, config_id])?;
    Ok(id)
}

impl Store {

    // ------------------------------------------------------------ import

    pub fn import_package(
        &mut self,
        path: impl AsRef<Path>,
        mut progress: impl FnMut(&str, f32),
    ) -> Result<ImportSummary> {
        progress("Abrindo arquivo", 0.0);
        let mut pkg = Package::open(path)?;
        let tmp = pkg.extract_collection()?;
        progress("Lendo baralhos", 0.05);
        let col = read_collection(tmp.path())?;
        let mut summary = ImportSummary::default();

        let now = now_secs();
        let today = today();
        let anki_today = (now - col.crt).div_euclid(86_400);
        let day_shift = today - anki_today;

        let tx = self.conn.unchecked_transaction()?;

        // deck configs
        let mut cfg_map: HashMap<i64, i64> = HashMap::new();
        for c in &col.deck_configs {
            let exists: Option<String> = tx
                .query_row("select json from deck_configs where id = ?", [c.id], |r| r.get(0))
                .optional()?;
            if exists.is_none() {
                let mut c = c.clone();
                if c.new_per_day == 0 && c.reviews_per_day == 0 {
                    c.new_per_day = 20;
                    c.reviews_per_day = 200;
                }
                put_deck_config(&tx, &c)?;
            }
            cfg_map.insert(c.id, c.id);
        }

        // notetypes
        let mut nt_map: HashMap<i64, i64> = HashMap::new();
        let mut nt_kind: HashMap<i64, NotetypeKind> = HashMap::new();
        for nt in &col.notetypes {
            let target = match get_notetype(&tx, nt.id) {
                Ok(existing) if existing.fields == nt.fields && existing.templates.len() == nt.templates.len() => {
                    let mut upd = nt.clone();
                    upd.id = existing.id;
                    put_notetype(&tx, &upd)?;
                    existing.id
                }
                Ok(_) => {
                    let mut n = nt.clone();
                    n.id = next_id(&tx, "notetypes")?;
                    put_notetype(&tx, &n)?;
                    n.id
                }
                Err(_) => {
                    put_notetype(&tx, nt)?;
                    nt.id
                }
            };
            nt_map.insert(nt.id, target);
            nt_kind.insert(nt.id, nt.kind);
        }

        // decks that actually hold cards (plus their parents)
        let used_decks: HashSet<i64> = col
            .cards
            .iter()
            .map(|c| if c.odid != 0 { c.odid } else { c.deck_id })
            .collect();
        let mut deck_map: HashMap<i64, i64> = HashMap::new();
        let mut decks_sorted: Vec<&Deck> = col.decks.iter().filter(|d| !d.filtered).collect();
        decks_sorted.sort_by(|a, b| a.name.cmp(&b.name));
        for d in decks_sorted {
            let used = used_decks.contains(&d.id)
                || col.decks.iter().any(|o| used_decks.contains(&o.id) && o.name.starts_with(&format!("{}::", d.name)));
            if !used {
                continue;
            }
            let cfg = *cfg_map.get(&d.config_id).unwrap_or(&1);
            let cfg = if tx.query_row("select count(*) from deck_configs where id=?", [cfg], |r| r.get::<_, i64>(0))? > 0 { cfg } else { 1 };
            let id = get_or_create_deck(&tx, &d.name, cfg)?;
            if !d.description.is_empty() {
                tx.execute("update decks set description = ? where id = ?", params![d.description, id])?;
            }
            deck_map.insert(d.id, id);
            if !d.name.contains("::") || used_decks.contains(&d.id) {
                summary.decks.push(d.name.clone());
            }
        }
        let fallback_deck = match deck_map.values().next() {
            Some(id) => *id,
            None => get_or_create_deck(&tx, "Importados", 1)?,
        };

        // notes
        progress("Importando notas", 0.15);
        let mut note_map: HashMap<i64, i64> = HashMap::new();
        let mut new_notes: HashSet<i64> = HashSet::new();
        let mut next_note_id = next_id(&tx, "notes")?;
        for n in &col.notes {
            let Some(&ntid) = nt_map.get(&n.notetype_id) else { continue };
            let existing: Option<(i64, i64)> = tx
                .query_row("select id, mtime from notes where guid = ?", [&n.guid], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            match existing {
                Some((id, mtime)) => {
                    if n.mtime > mtime {
                        tx.execute(
                            "update notes set fields = ?, tags = ?, mtime = ?, notetype_id = ? where id = ?",
                            params![n.fields, n.tags, n.mtime, ntid, id],
                        )?;
                        summary.notes_updated += 1;
                    } else {
                        summary.notes_skipped += 1;
                    }
                    note_map.insert(n.id, id);
                }
                None => {
                    let taken: bool = tx.query_row("select count(*) from notes where id = ?", [n.id], |r| r.get::<_, i64>(0))? > 0;
                    let id = if taken {
                        next_note_id += 1;
                        next_note_id
                    } else {
                        n.id
                    };
                    tx.execute(
                        "insert into notes (id, guid, notetype_id, mtime, tags, fields) values (?, ?, ?, ?, ?, ?)",
                        params![id, n.guid, ntid, n.mtime, n.tags, n.fields],
                    )?;
                    note_map.insert(n.id, id);
                    new_notes.insert(id);
                    summary.notes_added += 1;
                }
            }
        }

        // cards
        progress("Importando cartas e progresso", 0.3);
        let new_pos_base: i64 = tx.query_row("select coalesce(max(due), 0) + 1 from cards where ctype = 0", [], |r| r.get(0))?;
        let last_review_by_card: HashMap<i64, i64> = {
            let mut m = HashMap::new();
            for r in &col.revlog {
                let e = m.entry(r.card_id).or_insert(0);
                if r.id / 1000 > *e {
                    *e = r.id / 1000;
                }
            }
            m
        };
        let mut card_map: HashMap<i64, i64> = HashMap::new();
        let mut next_card_id = next_id(&tx, "cards")?;
        for c in &col.cards {
            let Some(&nid) = note_map.get(&c.note_id) else { continue };
            let exists: Option<i64> = tx
                .query_row("select id from cards where note_id = ? and ord = ?", params![nid, c.ord], |r| r.get(0))
                .optional()?;
            if let Some(id) = exists {
                card_map.insert(c.id, id);
                continue;
            }
            let src_deck = if c.odid != 0 { c.odid } else { c.deck_id };
            let deck_id = *deck_map.get(&src_deck).unwrap_or(&fallback_deck);
            let raw_due = if c.odid != 0 && c.odue != 0 { c.odue } else { c.due };
            let mut ctype = c.ctype;
            let mut queue = if c.queue == -2 || c.queue == -3 || c.queue == 4 {
                match ctype {
                    0 => 0,
                    2 => 2,
                    _ => 1,
                }
            } else {
                c.queue
            };
            // translate due into our units based on the card's type
            let due = match ctype {
                0 => new_pos_base + raw_due.max(0),
                2 => raw_due + day_shift,
                _ => {
                    if c.queue == 1 || (queue == 1 && raw_due > 1_000_000_000) {
                        raw_due
                    } else if raw_due < 1_000_000_000 {
                        // day-learning stored as days
                        if queue == 1 {
                            queue = 3;
                        }
                        raw_due + day_shift
                    } else {
                        raw_due
                    }
                }
            };
            if ctype < 0 || ctype > 3 {
                ctype = 0;
                queue = 0;
            }
            let data: serde_json::Value = serde_json::from_str(&c.data).unwrap_or(serde_json::Value::Null);
            let mut stability = data.get("s").and_then(|v| v.as_f64()).map(|v| v as f32);
            let mut difficulty = data.get("d").and_then(|v| v.as_f64()).map(|v| v as f32);
            if stability.is_none() && (ctype == 2 || ctype == 3) {
                let m = Fsrs::from_sm2(c.ivl, c.factor);
                stability = Some(m.stability);
                difficulty = Some(m.difficulty);
            }
            let last_review = data
                .get("lrt")
                .and_then(|v| v.as_i64())
                .or_else(|| last_review_by_card.get(&c.id).copied())
                .or_else(|| {
                    (ctype == 2).then(|| {
                        let day = due - c.ivl;
                        now - (today - day) * 86_400
                    })
                });
            let taken: bool = tx.query_row("select count(*) from cards where id = ?", [c.id], |r| r.get::<_, i64>(0))? > 0;
            let id = if taken {
                next_card_id += 1;
                next_card_id
            } else {
                c.id
            };
            tx.execute(
                "insert into cards (id, note_id, deck_id, ord, mtime, ctype, queue, due, ivl, factor, reps, lapses, left, flags, stability, difficulty, last_review)
                 values (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    id, nid, deck_id, c.ord, c.mtime, ctype, queue, due, c.ivl, c.factor, c.reps, c.lapses,
                    c.left % 1000, c.flags, stability, difficulty, last_review
                ],
            )?;
            card_map.insert(c.id, id);
            summary.cards_added += 1;
        }

        for r in &col.revlog {
            let Some(&cid) = card_map.get(&r.card_id) else { continue };
            tx.execute(
                "insert or ignore into revlog (id, card_id, ease, ivl, last_ivl, factor, time, rtype) values (?, ?, ?, ?, ?, ?, ?, ?)",
                params![r.id, cid, r.ease, r.ivl, r.last_ivl, r.factor, r.time, r.rtype],
            )?;
        }
        tx.commit()?;

        // media
        let total = pkg.media.len().max(1) as f32;
        let entries = pkg.media.clone();
        for (i, e) in entries.iter().enumerate() {
            if i % 200 == 0 {
                progress("Copiando áudios e imagens", 0.4 + 0.6 * (i as f32 / total));
            }
            let Some(name) = safe_media_name(&e.filename) else { continue };
            let dest = self.media_dir.join(&name);
            if dest.exists() {
                continue;
            }
            let bytes = pkg.read_media(e)?;
            std::fs::write(&dest, bytes)?;
            summary.media_added += 1;
        }
        progress("Pronto", 1.0);
        let _ = new_notes;
        let _ = nt_kind;
        Ok(summary)
    }

    // ------------------------------------------------------------ decks & counts

    fn all_decks(&self) -> Result<Vec<(i64, String)>> {
        Ok(self
            .conn
            .prepare("select id, name from decks order by name collate nocase")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    fn subtree_ids(&self, deck_id: i64) -> Result<Vec<i64>> {
        let name: String = self.conn.query_row("select name from decks where id = ?", [deck_id], |r| r.get(0))?;
        let prefix = format!("{name}::");
        Ok(self
            .all_decks()?
            .into_iter()
            .filter(|(id, n)| *id == deck_id || n.starts_with(&prefix))
            .map(|(id, _)| id)
            .collect())
    }

    fn id_list(ids: &[i64]) -> String {
        ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
    }

    pub fn study_counts(&self, deck_id: i64) -> Result<StudyCounts> {
        let ids = Self::id_list(&self.subtree_ids(deck_id)?);
        let cfg = self.deck_config_for(deck_id)?;
        let today = today();
        let now = now_secs();
        let (new_done, rev_done): (i64, i64) = self.conn.query_row(
            &format!("select coalesce(sum(new_done),0), coalesce(sum(rev_done),0) from daily where day = ? and deck_id in ({ids})"),
            [today],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let q = |sql: &str| -> Result<i64> { Ok(self.conn.query_row(sql, [], |r| r.get(0))?) };
        let learn = q(&format!(
            "select count(*) from cards where deck_id in ({ids}) and ((queue = 1 and due <= {}) or (queue = 3 and due <= {today}))",
            now + LEARN_AHEAD_SECS
        ))?;
        let review = q(&format!("select count(*) from cards where deck_id in ({ids}) and queue = 2 and due <= {today}"))?;
        let new = q(&format!("select count(*) from cards where deck_id in ({ids}) and queue = 0"))?;
        let rev_left = (cfg.reviews_per_day as i64 - rev_done).max(0);
        let new_left = (cfg.new_per_day as i64 - new_done).max(0).min(rev_left.max(0) + cfg.new_per_day as i64);
        Ok(StudyCounts {
            new_count: new.min(new_left) as u32,
            learn_count: learn as u32,
            review_count: review.min(rev_left) as u32,
        })
    }

    pub fn deck_tree(&self) -> Result<Vec<DeckNode>> {
        let decks = self.all_decks()?;
        let mut totals: HashMap<i64, u32> = HashMap::new();
        for row in self
            .conn
            .prepare("select deck_id, count(*) from cards group by deck_id")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, u32>(1)?)))?
        {
            let (d, n) = row?;
            totals.insert(d, n);
        }
        fn build(store: &Store, decks: &[(i64, String)], parent: Option<&str>, totals: &HashMap<i64, u32>) -> Result<Vec<DeckNode>> {
            let mut out = Vec::new();
            for (id, name) in decks {
                let is_child = match parent {
                    None => !name.contains("::"),
                    Some(p) => name.strip_prefix(&format!("{p}::")).map(|r| !r.contains("::")).unwrap_or(false),
                };
                if !is_child {
                    continue;
                }
                let children = build(store, decks, Some(name), totals)?;
                let counts = store.study_counts(*id)?;
                let total = totals.get(id).copied().unwrap_or(0) + children.iter().map(|c| c.total_cards).sum::<u32>();
                if total == 0 && name == "Padrão" {
                    continue;
                }
                out.push(DeckNode {
                    id: *id,
                    name: name.rsplit("::").next().unwrap_or(name).to_string(),
                    full_name: name.clone(),
                    new_count: counts.new_count,
                    learn_count: counts.learn_count,
                    review_count: counts.review_count,
                    total_cards: total,
                    children,
                });
            }
            Ok(out)
        }
        build(self, &decks, None, &totals)
    }

    pub fn home_stats(&self) -> Result<HomeStats> {
        let mut days: Vec<i64> = self
            .conn
            .prepare("select distinct id / 1000 from revlog where id > ? order by id desc")?
            .query_map([(now_secs() - 400 * 86_400) * 1000], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(day_number)
            .collect();
        days.dedup();
        let today = today();
        let mut streak = 0u32;
        let mut expect = if days.first() == Some(&today) { today } else { today - 1 };
        for d in days {
            if d == expect {
                streak += 1;
                expect -= 1;
            } else if d < expect {
                break;
            }
        }
        let reviewed_today: u32 = self.conn.query_row(
            "select coalesce(sum(new_done + rev_done), 0) from daily where day = ?",
            [today],
            |r| r.get(0),
        )?;
        let total_cards: u32 = self.conn.query_row("select count(*) from cards", [], |r| r.get(0))?;
        Ok(HomeStats { streak, reviewed_today, total_cards })
    }

    // ------------------------------------------------------------ studying

    /// Picks the next card to study in this deck (and its sub-decks).
    pub fn next_card(&self, deck_id: i64) -> Result<Option<CardView>> {
        let ids = Self::id_list(&self.subtree_ids(deck_id)?);
        let today = today();
        let now = now_secs();
        let counts = self.study_counts(deck_id)?;
        let one = |sql: String| -> Result<Option<i64>> { Ok(self.conn.query_row(&sql, [], |r| r.get(0)).optional()?) };

        // 1. learning cards that are due now
        if let Some(id) = one(format!(
            "select id from cards where deck_id in ({ids}) and queue = 1 and due <= {now} order by due limit 1"
        ))? {
            return self.card_view(id).map(Some);
        }
        // 2. interleave reviews and new cards
        let reviews = counts.review_count + counts.learn_count;
        let want_new = counts.new_count > 0
            && (reviews == 0 || {
                let done_today: i64 = self.conn.query_row(
                    &format!("select coalesce(sum(new_done + rev_done),0) from daily where day = {today} and deck_id in ({ids})"),
                    [],
                    |r| r.get(0),
                )?;
                done_today % 4 == 3
            });
        if !want_new && counts.review_count > 0 {
            if let Some(id) = one(format!(
                "select id from cards where deck_id in ({ids}) and queue in (2, 3) and due <= {today} order by due, random() limit 1"
            ))? {
                return self.card_view(id).map(Some);
            }
        }
        if counts.learn_count > 0 {
            if let Some(id) = one(format!(
                "select id from cards where deck_id in ({ids}) and queue = 3 and due <= {today} order by due limit 1"
            ))? {
                return self.card_view(id).map(Some);
            }
        }
        if counts.new_count > 0 {
            if let Some(id) = one(format!("select id from cards where deck_id in ({ids}) and queue = 0 order by due, ord limit 1"))? {
                return self.card_view(id).map(Some);
            }
        }
        if counts.review_count > 0 {
            if let Some(id) = one(format!(
                "select id from cards where deck_id in ({ids}) and queue = 2 and due <= {today} order by due limit 1"
            ))? {
                return self.card_view(id).map(Some);
            }
        }
        // 3. learning cards due a bit later (learn ahead)
        if let Some(id) = one(format!(
            "select id from cards where deck_id in ({ids}) and queue = 1 and due <= {} order by due limit 1",
            now + LEARN_AHEAD_SECS
        ))? {
            return self.card_view(id).map(Some);
        }
        Ok(None)
    }

    fn sched_card(&self, card_id: i64) -> Result<SchedCard> {
        Ok(self.conn.query_row(
            "select id, deck_id, ctype, queue, due, ivl, factor, reps, lapses, left, stability, difficulty, last_review from cards where id = ?",
            [card_id],
            |r| {
                Ok(SchedCard {
                    id: r.get(0)?,
                    deck_id: r.get(1)?,
                    ctype: r.get(2)?,
                    queue: r.get(3)?,
                    due: r.get(4)?,
                    ivl: r.get(5)?,
                    factor: r.get(6)?,
                    reps: r.get(7)?,
                    lapses: r.get(8)?,
                    left: r.get(9)?,
                    stability: r.get(10)?,
                    difficulty: r.get(11)?,
                    last_review: r.get(12)?,
                })
            },
        )?)
    }

    pub fn card_view(&self, card_id: i64) -> Result<CardView> {
        let (note_id, deck_id, ord, flags): (i64, i64, u32, u32) = self.conn.query_row(
            "select note_id, deck_id, ord, flags from cards where id = ?",
            [card_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let (ntid, fields, tags): (i64, String, String) = self.conn.query_row(
            "select notetype_id, fields, tags from notes where id = ?",
            [note_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let deck_name: String = self.conn.query_row("select name from decks where id = ?", [deck_id], |r| r.get(0))?;
        let nt = self.notetype(ntid)?;
        let values: Vec<&str> = fields.split(FIELD_SEP).collect();
        let map: HashMap<&str, &str> = nt
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| (f.as_str(), values.get(i).copied().unwrap_or("")))
            .collect();
        let is_cloze = nt.kind == NotetypeKind::Cloze;
        let tmpl = if is_cloze { &nt.templates[0] } else { nt.templates.get(ord as usize).unwrap_or(&nt.templates[0]) };
        let ctx = RenderContext {
            fields: map,
            card_ord: ord,
            is_cloze,
            template_name: &tmpl.name,
            notetype_name: &nt.name,
            deck_name: &deck_name,
            tags: &tags,
            flag: flags & 7,
        };
        let r = render_card(&tmpl.qfmt, &tmpl.afmt, &ctx);
        let cfg = self.deck_config_for(deck_id)?;
        let sc = self.sched_card(card_id)?;
        let now = now_secs();
        let intervals = [1u8, 2, 3, 4].map(|rating| {
            let o = schedule(&sc, rating, &cfg, now, today(), false);
            describe_interval(&o, now, today())
        });
        Ok(CardView {
            card_id,
            note_id,
            question: r.question,
            answer: r.answer,
            question_av: r.question_av,
            answer_av: r.answer_av,
            css: nt.css,
            ord,
            deck_name,
            autoplay: cfg.autoplay,
            intervals,
            queue: sc.queue,
        })
    }

    /// Records an answer (1 = Again, 2 = Hard, 3 = Good, 4 = Easy).
    pub fn answer_card(&self, card_id: i64, rating: u8, time_ms: i64) -> Result<()> {
        let sc = self.sched_card(card_id)?;
        let cfg = self.deck_config_for(sc.deck_id)?;
        let now = now_secs();
        let today = today();
        let o = schedule(&sc, rating.clamp(1, 4), &cfg, now, today, true);
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "update cards set ctype = ?, queue = ?, due = ?, ivl = ?, left = ?, lapses = ?, reps = reps + 1,
             stability = ?, difficulty = ?, last_review = ?, factor = ?, mtime = ? where id = ?",
            params![
                o.ctype, o.queue, o.due, o.ivl, o.left, o.lapses, o.memory.stability, o.memory.difficulty, now,
                (o.memory.difficulty * 100.0) as i64, now, card_id
            ],
        )?;
        let mut rid = chrono::Utc::now().timestamp_millis();
        while tx.query_row("select count(*) from revlog where id = ?", [rid], |r| r.get::<_, i64>(0))? > 0 {
            rid += 1;
        }
        tx.execute(
            "insert into revlog (id, card_id, ease, ivl, last_ivl, factor, time, rtype) values (?, ?, ?, ?, ?, ?, ?, ?)",
            params![rid, card_id, rating, o.log_ivl, sc.ivl, (o.memory.difficulty * 100.0) as i64, time_ms.min(60_000), o.rtype],
        )?;
        let (new_inc, rev_inc) = if sc.ctype == 0 { (1, 0) } else if sc.queue == 2 { (0, 1) } else { (0, 0) };
        tx.execute(
            "insert into daily (day, deck_id, new_done, rev_done) values (?, ?, ?, ?)
             on conflict(day, deck_id) do update set new_done = new_done + excluded.new_done, rev_done = rev_done + excluded.rev_done",
            params![today, sc.deck_id, new_inc, rev_inc],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_suspended(&self, card_id: i64, suspended: bool) -> Result<()> {
        if suspended {
            self.conn.execute("update cards set queue = -1 where id = ?", [card_id])?;
        } else {
            self.conn.execute(
                "update cards set queue = case ctype when 0 then 0 when 2 then 2 else 1 end where id = ? and queue = -1",
                [card_id],
            )?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ creating notes

    pub fn add_note(&self, notetype_id: i64, deck_id: i64, fields: &[String], tags: &str) -> Result<i64> {
        let nt = self.notetype(notetype_id)?;
        let mut values: Vec<String> = fields.to_vec();
        values.resize(nt.fields.len(), String::new());
        let joined = values.join(&FIELD_SEP.to_string());
        let deck_name: String = self.conn.query_row("select name from decks where id = ?", [deck_id], |r| r.get(0))?;
        let map: HashMap<&str, &str> = nt.fields.iter().map(|s| s.as_str()).zip(values.iter().map(|s| s.as_str())).collect();
        let ords: Vec<u32> = if nt.kind == NotetypeKind::Cloze {
            values.iter().flat_map(|v| cloze_numbers(v)).map(|n| n.saturating_sub(1)).collect::<HashSet<_>>().into_iter().collect()
        } else {
            nt.templates
                .iter()
                .enumerate()
                .filter(|(i, t)| {
                    let ctx = RenderContext {
                        fields: map.clone(),
                        card_ord: *i as u32,
                        is_cloze: false,
                        template_name: &t.name,
                        notetype_name: &nt.name,
                        deck_name: &deck_name,
                        tags,
                        flag: 0,
                    };
                    question_nonempty(&t.qfmt, &ctx)
                })
                .map(|(i, _)| i as u32)
                .collect()
        };
        if ords.is_empty() {
            return Err(Error::Other(
                if nt.kind == NotetypeKind::Cloze { "Use {{c1::...}} para criar uma omissão." } else { "Preencha o campo da frente." }.into(),
            ));
        }
        let tx = self.conn.unchecked_transaction()?;
        let nid = self.next_id("notes")?;
        let now = now_secs();
        tx.execute(
            "insert into notes (id, guid, notetype_id, mtime, tags, fields) values (?, ?, ?, ?, ?, ?)",
            params![nid, new_guid(), notetype_id, now, tags.trim(), joined],
        )?;
        let pos: i64 = tx.query_row("select coalesce(max(due), 0) + 1 from cards where ctype = 0", [], |r| r.get(0))?;
        let mut cid = self.next_id("cards")?;
        let mut ords = ords;
        ords.sort_unstable();
        for ord in ords {
            tx.execute(
                "insert into cards (id, note_id, deck_id, ord, mtime, ctype, queue, due, ivl, factor, reps, lapses, left)
                 values (?, ?, ?, ?, ?, 0, 0, ?, 0, 0, 0, 0, 0)",
                params![cid, nid, deck_id, ord, now, pos],
            )?;
            cid += 1;
        }
        tx.commit()?;
        Ok(nid)
    }
}

fn new_guid() -> String {
    use rand::Rng;
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-./:;<=>?@[]^_`{|}~";
    let mut rng = rand::rng();
    (0..10).map(|_| CHARS[rng.random_range(0..CHARS.len())] as char).collect()
}

pub fn safe_media_name(name: &str) -> Option<String> {
    let n = name.trim();
    if n.is_empty() || n.contains('/') || n.contains('\\') || n == "." || n == ".." || n.contains(':') && cfg!(windows) {
        return None;
    }
    Some(n.to_string())
}

fn fuzz(ivl: i64) -> i64 {
    use rand::Rng;
    if ivl < 3 {
        return ivl;
    }
    let spread = ((ivl as f64) * 0.05).max(1.0).round() as i64;
    ivl + rand::rng().random_range(-spread..=spread)
}

fn schedule(c: &SchedCard, rating: u8, cfg: &DeckConfig, now: i64, today: i64, apply_fuzz: bool) -> Outcome {
    let fsrs = Fsrs::new(&cfg.fsrs_params);
    let prev = match (c.stability, c.difficulty) {
        (Some(s), Some(d)) if c.ctype != 0 => Some(MemoryState { stability: s, difficulty: d }),
        _ if c.ctype != 0 => Some(Fsrs::from_sm2(c.ivl, c.factor)),
        _ => None,
    };
    let elapsed = c.last_review.map(|lr| (today - day_number(lr)).max(0) as f32).unwrap_or(0.0);
    let memory = fsrs.next_state(prev, elapsed, rating);
    let dr = cfg.desired_retention;
    let review_ivl = |m: &MemoryState, min: i64| -> i64 {
        let raw = fsrs.interval(m.stability, dr).round() as i64;
        let v = raw.max(min).max(1).min(cfg.max_interval as i64);
        if apply_fuzz { fuzz(v).max(min).max(1) } else { v }
    };
    let graduate = |min: i64, rtype: i64| -> Outcome {
        let ivl = review_ivl(&memory, min);
        Outcome { ctype: 2, queue: 2, due: today + ivl, ivl, left: 0, lapses: c.lapses, memory, log_ivl: ivl, rtype }
    };
    let step_outcome = |ctype: i8, minutes: f32, left: i64, lapses: i64, rtype: i64| -> Outcome {
        let secs = (minutes * 60.0).round() as i64;
        if secs >= 86_400 {
            let days = secs / 86_400;
            Outcome { ctype, queue: 3, due: today + days, ivl: 0, left, lapses, memory, log_ivl: days, rtype }
        } else {
            Outcome { ctype, queue: 1, due: now + secs, ivl: 0, left, lapses, memory, log_ivl: -secs, rtype }
        }
    };

    match c.ctype {
        2 => {
            // review
            if rating == 1 {
                let lapses = c.lapses + 1;
                if cfg.relearn_steps.is_empty() {
                    let mut o = graduate(1, 1);
                    o.lapses = lapses;
                    o
                } else {
                    step_outcome(3, cfg.relearn_steps[0], cfg.relearn_steps.len() as i64, lapses, 1)
                }
            } else {
                let mut o = graduate(if rating == 2 { 1 } else { (c.ivl + 1).min(cfg.max_interval as i64) }, 1);
                if rating == 4 {
                    let good = fsrs.next_state(prev, elapsed, 3);
                    let good_ivl = fsrs.interval(good.stability, dr).round() as i64;
                    if o.ivl <= good_ivl {
                        o.ivl = (good_ivl + 1).min(cfg.max_interval as i64);
                        o.due = today + o.ivl;
                        o.log_ivl = o.ivl;
                    }
                }
                o
            }
        }
        _ => {
            // new, learning or relearning
            let relearn = c.ctype == 3;
            let steps: &[f32] = if relearn { &cfg.relearn_steps } else { &cfg.learn_steps };
            let rtype = if relearn { 2 } else { 0 };
            let ctype_learning = if relearn { 3 } else { 1 };
            if steps.is_empty() {
                return if rating == 1 && !relearn {
                    step_outcome(1, 1.0, 0, c.lapses, rtype)
                } else {
                    graduate(1, rtype)
                };
            }
            let total = steps.len() as i64;
            let left = if c.ctype == 0 || c.left <= 0 { total } else { c.left.min(total) };
            let cur = (total - left).clamp(0, total - 1) as usize;
            match rating {
                1 => step_outcome(ctype_learning, steps[0], total, c.lapses, rtype),
                2 => {
                    let delay = if cur == 0 && steps.len() > 1 {
                        (steps[0] + steps[1]) / 2.0
                    } else if cur == 0 {
                        steps[0] * 1.5
                    } else {
                        steps[cur]
                    };
                    step_outcome(ctype_learning, delay, left, c.lapses, rtype)
                }
                3 => {
                    if left > 1 {
                        step_outcome(ctype_learning, steps[cur + 1], left - 1, c.lapses, rtype)
                    } else {
                        graduate(if relearn { 1 } else { cfg.graduating_interval_good.max(1) as i64 }.min(1), rtype)
                    }
                }
                _ => {
                    let min = if relearn { 1 } else { cfg.graduating_interval_easy.max(1) as i64 };
                    let mut o = graduate(min.min(2), rtype);
                    if o.ivl < 2 {
                        o.ivl = 2;
                        o.due = today + 2;
                        o.log_ivl = 2;
                    }
                    o
                }
            }
        }
    }
}

fn describe_interval(o: &Outcome, now: i64, today: i64) -> String {
    if o.queue == 1 {
        let secs = (o.due - now).max(0);
        if secs < 3600 {
            format!("{} min", (secs as f64 / 60.0).round().max(1.0))
        } else {
            format!("{} h", (secs as f64 / 3600.0).round())
        }
    } else {
        let days = (o.due - today).max(1);
        match days {
            1 => "1 dia".to_string(),
            d if d < 31 => format!("{d} dias"),
            d if d < 365 => format!("{:.1} meses", d as f64 / 30.4).replace(".0 ", " ").replace('.', ","),
            d => format!("{:.1} anos", d as f64 / 365.0).replace(".0 ", " ").replace('.', ","),
        }
    }
}
