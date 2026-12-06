use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::http::{header, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, State};
use tt_core::model::DeckConfig;
use tt_core::profiles::{Profile, Profiles};
use tt_core::store::{
    BrowseRow, CardView, DeckNode, HomeStats, ImportSummary, NoteEdit, NotetypeInfo, PackageInfo, Stats, StudyCounts,
    Store,
};

struct AppState {
    profiles: Mutex<Profiles>,
    /// Collection of the profile in use, once one is chosen.
    store: Mutex<Option<(String, Store)>>,
    media_dir: PathBuf,
    startup_file: Mutex<Option<String>>,
}

fn with_store<T>(state: &AppState, f: impl FnOnce(&mut Store) -> tt_core::Result<T>) -> CmdResult<T> {
    let mut guard = state.store.lock().unwrap();
    match guard.as_mut() {
        Some((_, store)) => f(store).map_err(err),
        None => Err("Escolha um perfil primeiro.".into()),
    }
}

#[derive(Serialize)]
struct ProfilesView {
    profiles: Vec<Profile>,
    last_used: Option<String>,
    current: Option<String>,
}

#[tauri::command]
fn profiles(state: State<AppState>) -> ProfilesView {
    let p = state.profiles.lock().unwrap();
    ProfilesView {
        profiles: p.list().to_vec(),
        last_used: p.last_used().map(|s| s.to_string()),
        current: state.store.lock().unwrap().as_ref().map(|(id, _)| id.clone()),
    }
}

#[tauri::command]
fn create_profile(state: State<AppState>, name: String, color: String) -> CmdResult<Profile> {
    state.profiles.lock().unwrap().create(&name, &color).map_err(err)
}

#[tauri::command]
fn update_profile(state: State<AppState>, id: String, name: String, color: String) -> CmdResult<Profile> {
    state.profiles.lock().unwrap().update(&id, &name, &color).map_err(err)
}

#[tauri::command]
fn delete_profile(state: State<AppState>, id: String) -> CmdResult<()> {
    // same lock order as select_profile: profiles, then store
    let mut profiles = state.profiles.lock().unwrap();
    let mut store = state.store.lock().unwrap();
    if store.as_ref().map(|(cur, _)| cur == &id).unwrap_or(false) {
        *store = None;
    }
    profiles.delete(&id).map_err(err)
}

#[tauri::command]
fn select_profile(state: State<AppState>, id: String) -> CmdResult<Profile> {
    let mut profiles = state.profiles.lock().unwrap();
    let mut slot = state.store.lock().unwrap();
    *slot = None; // close the previous collection first
    let store = profiles.open(&id).map_err(err)?;
    let _ = store.backup(&profiles.backup_dir(&id), 10);
    *slot = Some((id.clone(), store));
    profiles.get(&id).cloned().map_err(err)
}

#[tauri::command]
fn set_volume(state: State<AppState>, volume: f32) -> CmdResult<()> {
    let cur = state.store.lock().unwrap().as_ref().map(|(id, _)| id.clone());
    match cur {
        Some(id) => state.profiles.lock().unwrap().set_volume(&id, volume).map_err(err),
        None => Ok(()),
    }
}

#[tauri::command]
async fn inspect_package(path: String) -> CmdResult<PackageInfo> {
    tauri::async_runtime::spawn_blocking(move || tt_core::store::inspect_package(&path))
        .await
        .map_err(err)?
        .map_err(err)
}

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Clone, Serialize)]
struct ImportProgress {
    stage: String,
    fraction: f32,
}

#[tauri::command]
fn deck_tree(state: State<AppState>) -> CmdResult<Vec<DeckNode>> {
    with_store(&state, |s| s.deck_tree())
}

#[tauri::command]
fn home_stats(state: State<AppState>) -> CmdResult<HomeStats> {
    with_store(&state, |s| s.home_stats())
}

#[tauri::command]
fn stats(state: State<AppState>, deck_id: Option<i64>) -> CmdResult<Stats> {
    with_store(&state, |s| s.stats(deck_id))
}

#[tauri::command]
fn browse(state: State<AppState>, query: String, deck_id: Option<i64>) -> CmdResult<Vec<BrowseRow>> {
    with_store(&state, |s| s.browse(&query, deck_id, 500))
}

#[tauri::command]
fn note_for_edit(state: State<AppState>, card_id: i64) -> CmdResult<NoteEdit> {
    with_store(&state, |s| s.note_for_edit(card_id))
}

#[tauri::command]
fn update_note(state: State<AppState>, note_id: i64, fields: Vec<String>, tags: String, deck_id: i64) -> CmdResult<()> {
    with_store(&state, |s| {
        s.update_note(note_id, &fields, &tags)?;
        s.move_note_cards(note_id, deck_id)
    })
}

#[tauri::command]
fn delete_note(state: State<AppState>, note_id: i64) -> CmdResult<()> {
    with_store(&state, |s| s.delete_note(note_id))
}

#[tauri::command]
fn set_suspended(state: State<AppState>, card_id: i64, suspended: bool) -> CmdResult<()> {
    with_store(&state, |s| s.set_suspended(card_id, suspended))
}

#[tauri::command]
fn add_media_file(state: State<AppState>, path: String) -> CmdResult<String> {
    with_store(&state, |s| s.add_media_file(std::path::Path::new(&path)))
}

#[tauri::command]
fn study_counts(state: State<AppState>, deck_id: i64) -> CmdResult<StudyCounts> {
    with_store(&state, |s| s.study_counts(deck_id))
}

#[tauri::command]
fn next_card(state: State<AppState>, deck_id: i64) -> CmdResult<Option<CardView>> {
    with_store(&state, |s| s.next_card(deck_id))
}

#[tauri::command]
fn answer_card(state: State<AppState>, card_id: i64, rating: u8, time_ms: i64) -> CmdResult<()> {
    with_store(&state, |s| s.answer_card(card_id, rating, time_ms))
}

#[tauri::command]
fn suspend_card(state: State<AppState>, card_id: i64) -> CmdResult<()> {
    with_store(&state, |s| s.set_suspended(card_id, true))
}

#[tauri::command]
async fn import_package(app: AppHandle, path: String, keep_progress: bool) -> CmdResult<ImportSummary> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let backup_dir = {
            let cur = state.store.lock().unwrap().as_ref().map(|(id, _)| id.clone());
            cur.map(|id| state.profiles.lock().unwrap().backup_dir(&id))
        };
        with_store(&state, |store| {
            if let Some(dir) = &backup_dir {
                let _ = store.backup(dir, 10);
            }
            store.import_package(&path, keep_progress, |stage, fraction| {
                let _ = handle.emit("import-progress", ImportProgress { stage: stage.to_string(), fraction });
            })
        })
    })
    .await
    .map_err(err)?
}

/// Copies another profile's decks into the current one, as new cards.
#[tauri::command]
async fn copy_from_profile(app: AppHandle, from: String) -> CmdResult<ImportSummary> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let (src, backup_dir) = {
            let profiles = state.profiles.lock().unwrap();
            profiles.get(&from).map_err(err)?;
            let cur = state.store.lock().unwrap().as_ref().map(|(id, _)| id.clone());
            if cur.as_deref() == Some(from.as_str()) {
                return Err("Escolha outro perfil.".to_string());
            }
            (profiles.dir(&from).join("collection.db"), cur.map(|id| profiles.backup_dir(&id)))
        };
        if !src.exists() {
            return Err("Esse perfil ainda não tem baralhos.".to_string());
        }
        with_store(&state, |store| {
            if let Some(dir) = &backup_dir {
                let _ = store.backup(dir, 10);
            }
            store.copy_from_collection(&src)
        })
    })
    .await
    .map_err(err)?
}

#[tauri::command]
fn notetypes(state: State<AppState>) -> CmdResult<Vec<NotetypeInfo>> {
    with_store(&state, |s| s.notetypes())
}

#[tauri::command]
fn add_note(state: State<AppState>, notetype_id: i64, deck_id: i64, fields: Vec<String>, tags: String) -> CmdResult<i64> {
    with_store(&state, |s| s.add_note(notetype_id, deck_id, &fields, &tags))
}

#[tauri::command]
fn create_deck(state: State<AppState>, name: String) -> CmdResult<i64> {
    with_store(&state, |s| s.get_or_create_deck(&name, 1))
}

#[tauri::command]
fn rename_deck(state: State<AppState>, deck_id: i64, name: String) -> CmdResult<()> {
    with_store(&state, |s| s.rename_deck(deck_id, &name))
}

#[tauri::command]
fn delete_deck(state: State<AppState>, deck_id: i64) -> CmdResult<()> {
    with_store(&state, |s| s.delete_deck(deck_id))
}

#[tauri::command]
fn deck_config(state: State<AppState>, deck_id: i64) -> CmdResult<DeckConfig> {
    with_store(&state, |s| s.deck_config_for(deck_id))
}

#[tauri::command]
fn set_deck_config(state: State<AppState>, deck_id: i64, config: DeckConfig) -> CmdResult<()> {
    with_store(&state, |s| s.update_deck_config(deck_id, config))
}

/// A .apkg/.colpkg the app was opened with (double-click), if any.
#[tauri::command]
fn take_startup_file(state: State<AppState>) -> Option<String> {
    state.startup_file.lock().unwrap().take()
}

fn package_arg(args: &[String]) -> Option<String> {
    args.iter()
        .skip(1)
        .find(|a| {
            let l = a.to_lowercase();
            l.ends_with(".apkg") || l.ends_with(".colpkg")
        })
        .cloned()
}

fn mime_for(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "opus" => "audio/opus",
        "webm" => "video/webm",
        "mp4" => "video/mp4",
        "css" => "text/css",
        "js" => "text/javascript",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = package_arg(&args) {
                let _ = app.emit("open-package", path);
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let profiles = Profiles::load(&data).map_err(|e| e.to_string())?;
            let media_dir = profiles.media_dir();
            let args: Vec<String> = std::env::args().collect();
            app.manage(AppState {
                profiles: Mutex::new(profiles),
                store: Mutex::new(None),
                media_dir,
                startup_file: Mutex::new(package_arg(&args)),
            });
            Ok(())
        })
        // Serves deck images and audio: http://ttmedia.localhost/<file> (Windows)
        .register_uri_scheme_protocol("ttmedia", |ctx, request| {
            let state = ctx.app_handle().state::<AppState>();
            let raw = request.uri().path().trim_start_matches('/');
            let name = percent_encoding::percent_decode_str(raw).decode_utf8_lossy().to_string();
            let not_found = || Response::builder().status(StatusCode::NOT_FOUND).body(Vec::new()).unwrap();
            let Some(safe) = tt_core::store::safe_media_name(&name) else { return not_found() };
            match std::fs::read(state.media_dir.join(&safe)) {
                Ok(bytes) => Response::builder()
                    .header(header::CONTENT_TYPE, mime_for(&safe))
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(bytes)
                    .unwrap(),
                Err(_) => not_found(),
            }
        })
        .invoke_handler(tauri::generate_handler![
            copy_from_profile,
            deck_tree,
            home_stats,
            stats,
            browse,
            note_for_edit,
            update_note,
            delete_note,
            set_suspended,
            add_media_file,
            study_counts,
            next_card,
            answer_card,
            suspend_card,
            import_package,
            notetypes,
            add_note,
            create_deck,
            rename_deck,
            delete_deck,
            deck_config,
            set_deck_config,
            take_startup_file,
            profiles,
            create_profile,
            update_profile,
            delete_profile,
            select_profile,
            set_volume,
            inspect_package,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o TicoTico");
}
