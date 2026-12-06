use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;
use tauri::http::{header, Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, State};
use tt_core::model::DeckConfig;
use tt_core::store::{
    BrowseRow, CardView, DeckNode, HomeStats, ImportSummary, NoteEdit, NotetypeInfo, Stats, StudyCounts, Store,
};

struct AppState {
    store: Mutex<Store>,
    backup_dir: PathBuf,
    media_dir: PathBuf,
    startup_file: Mutex<Option<String>>,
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
    state.store.lock().unwrap().deck_tree().map_err(err)
}

#[tauri::command]
fn home_stats(state: State<AppState>) -> CmdResult<HomeStats> {
    state.store.lock().unwrap().home_stats().map_err(err)
}

#[tauri::command]
fn stats(state: State<AppState>, deck_id: Option<i64>) -> CmdResult<Stats> {
    state.store.lock().unwrap().stats(deck_id).map_err(err)
}

#[tauri::command]
fn browse(state: State<AppState>, query: String, deck_id: Option<i64>) -> CmdResult<Vec<BrowseRow>> {
    state.store.lock().unwrap().browse(&query, deck_id, 500).map_err(err)
}

#[tauri::command]
fn note_for_edit(state: State<AppState>, card_id: i64) -> CmdResult<NoteEdit> {
    state.store.lock().unwrap().note_for_edit(card_id).map_err(err)
}

#[tauri::command]
fn update_note(state: State<AppState>, note_id: i64, fields: Vec<String>, tags: String, deck_id: i64) -> CmdResult<()> {
    let store = state.store.lock().unwrap();
    store.update_note(note_id, &fields, &tags).map_err(err)?;
    store.move_note_cards(note_id, deck_id).map_err(err)
}

#[tauri::command]
fn delete_note(state: State<AppState>, note_id: i64) -> CmdResult<()> {
    state.store.lock().unwrap().delete_note(note_id).map_err(err)
}

#[tauri::command]
fn set_suspended(state: State<AppState>, card_id: i64, suspended: bool) -> CmdResult<()> {
    state.store.lock().unwrap().set_suspended(card_id, suspended).map_err(err)
}

#[tauri::command]
fn add_media_file(state: State<AppState>, path: String) -> CmdResult<String> {
    state.store.lock().unwrap().add_media_file(std::path::Path::new(&path)).map_err(err)
}

#[tauri::command]
fn study_counts(state: State<AppState>, deck_id: i64) -> CmdResult<StudyCounts> {
    state.store.lock().unwrap().study_counts(deck_id).map_err(err)
}

#[tauri::command]
fn next_card(state: State<AppState>, deck_id: i64) -> CmdResult<Option<CardView>> {
    state.store.lock().unwrap().next_card(deck_id).map_err(err)
}

#[tauri::command]
fn answer_card(state: State<AppState>, card_id: i64, rating: u8, time_ms: i64) -> CmdResult<()> {
    state.store.lock().unwrap().answer_card(card_id, rating, time_ms).map_err(err)
}

#[tauri::command]
fn suspend_card(state: State<AppState>, card_id: i64) -> CmdResult<()> {
    state.store.lock().unwrap().set_suspended(card_id, true).map_err(err)
}

#[tauri::command]
async fn import_package(app: AppHandle, path: String) -> CmdResult<ImportSummary> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let _ = store.backup(&state.backup_dir, 10);
        store.import_package(&path, |stage, fraction| {
            let _ = handle.emit("import-progress", ImportProgress { stage: stage.to_string(), fraction });
        })
    })
    .await
    .map_err(err)?
    .map_err(err)
}

#[tauri::command]
fn notetypes(state: State<AppState>) -> CmdResult<Vec<NotetypeInfo>> {
    state.store.lock().unwrap().notetypes().map_err(err)
}

#[tauri::command]
fn add_note(state: State<AppState>, notetype_id: i64, deck_id: i64, fields: Vec<String>, tags: String) -> CmdResult<i64> {
    state.store.lock().unwrap().add_note(notetype_id, deck_id, &fields, &tags).map_err(err)
}

#[tauri::command]
fn create_deck(state: State<AppState>, name: String) -> CmdResult<i64> {
    state.store.lock().unwrap().get_or_create_deck(&name, 1).map_err(err)
}

#[tauri::command]
fn rename_deck(state: State<AppState>, deck_id: i64, name: String) -> CmdResult<()> {
    state.store.lock().unwrap().rename_deck(deck_id, &name).map_err(err)
}

#[tauri::command]
fn delete_deck(state: State<AppState>, deck_id: i64) -> CmdResult<()> {
    state.store.lock().unwrap().delete_deck(deck_id).map_err(err)
}

#[tauri::command]
fn deck_config(state: State<AppState>, deck_id: i64) -> CmdResult<DeckConfig> {
    state.store.lock().unwrap().deck_config_for(deck_id).map_err(err)
}

#[tauri::command]
fn set_deck_config(state: State<AppState>, deck_id: i64, config: DeckConfig) -> CmdResult<()> {
    state.store.lock().unwrap().update_deck_config(deck_id, config).map_err(err)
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
            let store = Store::open(data.join("colecao")).map_err(|e| e.to_string())?;
            let backup_dir = data.join("backups");
            // one safety copy per app start (keeps the newest 10)
            let _ = store.backup(&backup_dir, 10);
            let media_dir = store.media_dir().to_path_buf();
            let args: Vec<String> = std::env::args().collect();
            app.manage(AppState {
                store: Mutex::new(store),
                backup_dir,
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
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o TicoTico");
}
