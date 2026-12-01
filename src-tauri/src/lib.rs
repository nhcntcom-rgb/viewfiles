//! viewfiles: the Tauri shell. Every disk read runs on a worker thread; the webview only
//! receives finished batches, so a slow share or a 100,000-file folder never freezes it.

mod settings;

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use vf_core::{archive, index, listing, preview};

struct App {
    index: Arc<Mutex<index::NameIndex>>,
    index_ready: Arc<AtomicBool>,
    watcher: Arc<Mutex<Option<index::Watcher>>>,
    listing_req: Arc<AtomicU64>,
    settings: Mutex<settings::Settings>,
}

#[derive(Clone, Serialize)]
struct Batch {
    req: u64,
    entries: Vec<listing::Entry>,
    done: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct Places {
    home: Option<String>,
    roots: Vec<String>,
    pinned: Vec<String>,
    show_hidden: bool,
}

#[tauri::command]
fn places(app: State<App>) -> Places {
    let s = app.settings.lock().unwrap();
    Places {
        home: dirs::home_dir().map(|p| p.to_string_lossy().into_owned()),
        roots: listing::roots(),
        pinned: s.pinned.clone(),
        show_hidden: s.show_hidden,
    }
}

/// Starts listing `path`; batches arrive as "listing" events tagged with `req`.
/// A newer request cancels the older one.
#[tauri::command]
fn list_dir(handle: AppHandle, app: State<App>, path: String, req: u64) {
    let current = app.listing_req.clone();
    current.store(req, Ordering::SeqCst);
    std::thread::spawn(move || {
        let cancelled = || current.load(Ordering::SeqCst) != req;
        let res = listing::list_dir(Path::new(&path), 2000, &cancelled, &mut |entries, done| {
            let _ = handle.emit("listing", Batch { req, entries, done, error: None });
        });
        if let Err(e) = res {
            let _ = handle.emit("listing", Batch { req, entries: vec![], done: true, error: Some(e) });
        }
    });
}

#[tauri::command]
async fn search(app: State<'_, App>, query: String) -> Result<Vec<index::Hit>, String> {
    let ix = app.index.clone();
    tauri::async_runtime::spawn_blocking(move || ix.lock().unwrap().search(&query, 500))
        .await
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct IndexStatus {
    ready: bool,
    entries: usize,
    roots: Vec<String>,
}

#[tauri::command]
fn index_status(app: State<App>) -> IndexStatus {
    let ready = app.index_ready.load(Ordering::SeqCst);
    let (entries, roots) = match app.index.try_lock() {
        Ok(ix) => (ix.len(), ix.roots().iter().map(|p| p.to_string_lossy().into_owned()).collect()),
        Err(_) => (0, vec![]),
    };
    IndexStatus { ready, entries, roots }
}

#[tauri::command]
async fn preview(path: String) -> Result<preview::Preview, String> {
    tauri::async_runtime::spawn_blocking(move || preview::kind(Path::new(&path)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn archive_list(path: String) -> Result<Vec<archive::ArchEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || archive::list(Path::new(&path)))
        .await
        .map_err(|e| e.to_string())?
}

/// Extracts one ZIP entry to the temp folder and opens it with the default app.
#[tauri::command]
async fn archive_open(handle: AppHandle, path: String, inner: String) -> Result<(), String> {
    let out = std::env::temp_dir().join("viewfiles");
    let file = tauri::async_runtime::spawn_blocking(move || archive::extract_zip_entry(Path::new(&path), &inner, &out))
        .await
        .map_err(|e| e.to_string())??;
    open_with_system(&handle, &file)
}

#[tauri::command]
fn open_path(handle: AppHandle, path: String) -> Result<(), String> {
    open_with_system(&handle, Path::new(&path))
}

#[tauri::command]
fn reveal(handle: AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    handle.opener().reveal_item_in_dir(&path).map_err(|e| e.to_string())
}

fn open_with_system(handle: &AppHandle, p: &Path) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    handle.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_pinned(app: State<App>, pinned: Vec<String>) -> Result<(), String> {
    let mut s = app.settings.lock().unwrap();
    s.pinned = pinned;
    settings::save(&s)
}

#[tauri::command]
fn set_show_hidden(app: State<App>, on: bool) -> Result<(), String> {
    let mut s = app.settings.lock().unwrap();
    s.show_hidden = on;
    settings::save(&s)
}

/// Builds the name index on a background thread (outside the lock, so searches keep
/// answering from the previous index), swaps it in, then starts the folder watcher.
fn start_index(app: &App, roots: Vec<PathBuf>) {
    let ix = app.index.clone();
    let ready = app.index_ready.clone();
    let slot = app.watcher.clone();
    std::thread::spawn(move || {
        let mut fresh = index::NameIndex::new();
        for r in &roots {
            fresh.add_root(r);
        }
        *ix.lock().unwrap() = fresh;
        ready.store(true, Ordering::SeqCst);
        let ix2 = ix.clone();
        let w = index::watch(&roots, std::time::Duration::from_millis(700), move |dirs| {
            let mut g = ix2.lock().unwrap();
            for d in dirs {
                g.refresh_dir(&d);
            }
        });
        *slot.lock().unwrap() = w.ok();
    });
}

pub fn run() {
    let s = settings::load();
    let roots = s.roots();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .manage(App {
            index: Arc::new(Mutex::new(index::NameIndex::new())),
            index_ready: Arc::new(AtomicBool::new(false)),
            watcher: Arc::new(Mutex::new(None)),
            listing_req: Arc::new(AtomicU64::new(0)),
            settings: Mutex::new(s),
        })
        .setup(move |app| {
            start_index(&app.state::<App>(), roots.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            places, list_dir, search, index_status, preview, archive_list, archive_open, open_path, reveal,
            set_pinned, set_show_hidden
        ])
        .run(tauri::generate_context!())
        .expect("error while running viewfiles");
}
