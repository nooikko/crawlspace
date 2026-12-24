pub mod insights;
pub mod kinds;
pub mod scanner;
pub mod tree;
pub mod treemap;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use scanner::ScanCtx;
use tree::{NodeInfo, Tree};

#[derive(Default)]
pub struct AppState {
    tree: RwLock<Option<Arc<Tree>>>,
    scan: Mutex<Option<Arc<ScanCtx>>>,
    pool: Mutex<Option<Arc<rayon::ThreadPool>>>,
}

impl AppState {
    fn pool(&self) -> Arc<rayon::ThreadPool> {
        self.pool.lock().get_or_insert_with(|| Arc::new(scanner::build_pool())).clone()
    }
    fn tree(&self) -> Result<Arc<Tree>, String> {
        self.tree.read().clone().ok_or_else(|| "Nothing scanned yet".to_string())
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    files: u64,
    dirs: u64,
    bytes: u64,
    denied: u64,
    elapsed_ms: u64,
    current: String,
    live: Vec<scanner::LiveItem>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub root: String,
    pub files: u64,
    pub dirs: u64,
    pub nodes: u64,
    pub bytes: u64,
    pub logical: u64,
    pub denied: u64,
    pub denied_paths: Vec<String>,
    pub scan_ms: u64,
    pub build_ms: u64,
    pub cancelled: bool,
    pub volume_total: u64,
    pub volume_free: u64,
}

fn progress_of(ctx: &ScanCtx) -> Progress {
    Progress {
        files: ctx.files.load(Ordering::Relaxed),
        dirs: ctx.dirs.load(Ordering::Relaxed),
        bytes: ctx.bytes.load(Ordering::Relaxed),
        denied: ctx.denied.load(Ordering::Relaxed),
        elapsed_ms: ctx.started.elapsed().as_millis() as u64,
        current: ctx.current.lock().clone(),
        live: ctx.live_snapshot(),
    }
}

/// Scan and build the tree. Shared by the app and the benchmark binary.
pub fn run_scan(pool: &rayon::ThreadPool, ctx: &ScanCtx, root: &str) -> (Tree, ScanSummary) {
    let t0 = Instant::now();
    let raw = pool.install(|| scanner::scan_root(ctx, root));
    let scan_ms = t0.elapsed().as_millis() as u64;
    let (files, nodes, bytes, logical) = (raw.file_count, raw.node_count, raw.size, raw.logical);
    let t1 = Instant::now();
    let tree = pool.install(|| Tree::build(raw, root.to_string()));
    let build_ms = t1.elapsed().as_millis() as u64;
    ctx.done.store(true, Ordering::Relaxed);
    let (volume_total, volume_free) = volume_space(root);
    let summary = ScanSummary {
        root: root.to_string(),
        files,
        dirs: ctx.dirs.load(Ordering::Relaxed),
        nodes,
        bytes,
        logical,
        denied: ctx.denied.load(Ordering::Relaxed),
        denied_paths: ctx.denied_paths.lock().iter().take(50).cloned().collect(),
        scan_ms,
        build_ms,
        cancelled: ctx.cancel.load(Ordering::Relaxed),
        volume_total,
        volume_free,
    };
    (tree, summary)
}

fn volume_space(path: &str) -> (u64, u64) {
    let Ok(c) = std::ffi::CString::new(path) else { return (0, 0) };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return (0, 0);
    }
    let bs = s.f_bsize as u64;
    (s.f_blocks * bs, s.f_bavail * bs)
}

#[tauri::command]
fn start_scan(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<(), String> {
    let path = if path.starts_with('~') { path.replacen('~', &insights::home(), 1) } else { path };
    if !std::path::Path::new(&path).is_dir() {
        return Err(format!("{path} is not a folder"));
    }
    if let Some(prev) = state.scan.lock().take() {
        prev.cancel.store(true, Ordering::Relaxed);
    }
    let ctx = Arc::new(ScanCtx::new(&path));
    *state.scan.lock() = Some(ctx.clone());
    let pool = state.pool();

    // Progress ticker.
    {
        let ctx = ctx.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            let mut tick = 0u32;
            while !ctx.done.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(120));
                let p = progress_of(&ctx);
                tick += 1;
                if tick.is_multiple_of(84) {
                    eprintln!("[crawlspace] progress {} files, {} dirs, {} ms", p.files, p.dirs, p.elapsed_ms);
                }
                let _ = app.emit("scan-progress", p);
            }
        });
    }

    std::thread::Builder::new()
        .name("crawlspace-scan-main".into())
        .spawn(move || {
            let (tree, summary) = run_scan(&pool, &ctx, &path);
            let state = app.state::<AppState>();
            let current = state.scan.lock().as_ref().is_some_and(|c| Arc::ptr_eq(c, &ctx));
            if !current {
                return; // superseded by a newer scan
            }
            *state.scan.lock() = None;
            if summary.cancelled {
                let _ = app.emit("scan-cancelled", ());
                return;
            }
            eprintln!("[crawlspace] scanned {} files in {} ms (+{} ms build)", summary.files, summary.scan_ms, summary.build_ms);
            *state.tree.write() = Some(Arc::new(tree));
            let _ = app.emit("scan-done", summary);
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

use tauri::Manager;

#[tauri::command]
fn cancel_scan(state: State<'_, AppState>) {
    if let Some(c) = state.scan.lock().as_ref() {
        c.cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn node_info(state: State<'_, AppState>, id: u32) -> Result<NodeInfo, String> {
    let t = state.tree()?;
    check(&t, id)?;
    Ok(t.info(id))
}

#[tauri::command]
fn children(state: State<'_, AppState>, id: u32, limit: Option<usize>) -> Result<(Vec<NodeInfo>, usize), String> {
    let t = state.tree()?;
    check(&t, id)?;
    let limit = limit.unwrap_or(5000);
    let mut v: Vec<NodeInfo> = Vec::new();
    let mut total = 0usize;
    for c in t.children(id) {
        if v.len() < limit {
            v.push(t.info(c));
        }
        total += 1;
    }
    Ok((v, total))
}

#[tauri::command]
fn ancestors(state: State<'_, AppState>, id: u32) -> Result<Vec<u32>, String> {
    let t = state.tree()?;
    check(&t, id)?;
    let mut v = vec![id];
    let mut cur = t.nodes[id as usize].parent;
    while cur != u32::MAX {
        v.push(cur);
        cur = t.nodes[cur as usize].parent;
    }
    v.reverse();
    Ok(v)
}

#[tauri::command]
fn node_path(state: State<'_, AppState>, id: u32) -> Result<String, String> {
    let t = state.tree()?;
    check(&t, id)?;
    Ok(t.path(id))
}

#[tauri::command]
fn paths(state: State<'_, AppState>, ids: Vec<u32>) -> Result<Vec<String>, String> {
    let t = state.tree()?;
    ids.into_iter().map(|id| check(&t, id).map(|_| t.path(id))).collect()
}

#[tauri::command]
fn find_path(state: State<'_, AppState>, path: String) -> Result<Option<u32>, String> {
    Ok(state.tree()?.find(&path))
}

#[tauri::command]
fn breakdown(state: State<'_, AppState>, id: u32) -> Result<tree::Breakdown, String> {
    let t = state.tree()?;
    check(&t, id)?;
    Ok(t.breakdown(id))
}

#[tauri::command]
fn largest_files(state: State<'_, AppState>, id: u32, limit: usize, ext: Option<String>) -> Result<Vec<NodeInfo>, String> {
    let t = state.tree()?;
    check(&t, id)?;
    let ext_id = match ext {
        Some(e) => Some(t.ext_id(&e).ok_or("Unknown extension")?),
        None => None,
    };
    Ok(t.largest_files(id, limit.min(5000), ext_id).into_iter().map(|i| t.info(i)).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HiddenReport {
    items: Vec<NodeInfo>,
    total: u64,
    count: u64,
}

#[tauri::command]
fn hidden_items(state: State<'_, AppState>, id: u32, limit: usize) -> Result<HiddenReport, String> {
    let t = state.tree()?;
    check(&t, id)?;
    let (ids, total, count) = t.hidden_items(id, limit.min(5000));
    Ok(HiddenReport { items: ids.into_iter().map(|i| t.info(i)).collect(), total, count })
}

#[tauri::command]
fn get_insights(state: State<'_, AppState>) -> Result<Vec<insights::Insight>, String> {
    let t = state.tree()?;
    Ok(insights::insights(&t))
}

#[tauri::command]
fn app_footprints(state: State<'_, AppState>) -> Result<Option<Vec<insights::AppFootprint>>, String> {
    let t = state.tree()?;
    Ok(insights::app_footprints(&t))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn treemap(
    state: State<'_, AppState>,
    id: u32,
    width: u32,
    height: u32,
    scale: f32,
    dark: bool,
    kind: Option<u8>,
    ext: Option<String>,
) -> Result<tauri::ipc::Response, String> {
    let t = state.tree()?;
    check(&t, id)?;
    let highlight = match (kind, ext) {
        (_, Some(e)) => t.ext_id(&e).map(treemap::Highlight::Ext).unwrap_or(treemap::Highlight::None),
        (Some(k), None) => treemap::Highlight::Kind(k),
        _ => treemap::Highlight::None,
    };
    let opts = treemap::RenderOpts { highlight, dark, hatch: scale };
    let pool = state.pool();
    let bytes = pool.install(|| treemap::render(&t, id, width.min(8192), height.min(8192), &opts));
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn reveal(state: State<'_, AppState>, id: u32) -> Result<(), String> {
    let t = state.tree()?;
    check(&t, id)?;
    std::process::Command::new("open").arg("-R").arg(t.path(id)).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn trash_node(state: State<'_, AppState>, id: u32) -> Result<(), String> {
    let path = {
        let t = state.tree()?;
        check(&t, id)?;
        if id == 0 {
            return Err("Can't move the scanned folder itself to the Trash".into());
        }
        t.path(id)
    };
    trash::delete(&path).map_err(|e| format!("Couldn't move {path} to the Trash: {e}"))?;
    let mut guard = state.tree.write();
    if let Some(arc) = guard.as_mut() {
        // Clone-on-write only if a reader still holds the old snapshot.
        Arc::make_mut(arc).mark_deleted(id);
    }
    Ok(())
}

#[tauri::command]
fn open_full_disk_access() {
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .spawn();
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    label: String,
    path: String,
    total: u64,
    free: u64,
}

#[tauri::command]
fn places() -> Vec<Place> {
    let home = insights::home();
    let mut v = Vec::new();
    let (t, f) = volume_space("/");
    v.push(Place { label: "Macintosh HD".into(), path: "/".into(), total: t, free: f });
    let (t, f) = volume_space(&home);
    v.push(Place { label: "Home".into(), path: home.clone(), total: t, free: f });
    v.push(Place { label: "Library".into(), path: format!("{home}/Library"), total: t, free: f });
    v.push(Place { label: "Applications".into(), path: "/Applications".into(), total: t, free: f });
    if let Ok(rd) = std::fs::read_dir("/Volumes") {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_symlink() {
                continue; // "Macintosh HD" -> /
            }
            let path = p.to_string_lossy().into_owned();
            if !browsable(&path) {
                continue; // Recovery, snapshots and other system mounts
            }
            let (t, f) = volume_space(&path);
            v.push(Place { label: e.file_name().to_string_lossy().into_owned(), path, total: t, free: f });
        }
    }
    v
}

fn browsable(path: &str) -> bool {
    let Ok(c) = std::ffi::CString::new(path) else { return false };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return false;
    }
    const MNT_DONTBROWSE: u32 = 0x0010_0000;
    // Must be its own mount, not a plain folder on the boot volume.
    s.f_flags & MNT_DONTBROWSE == 0
        && unsafe { std::ffi::CStr::from_ptr(s.f_mntonname.as_ptr()) }.to_bytes() == path.as_bytes()
}

/// Debug hook: CRAWLSPACE_AUTOSCAN=<path> scans on launch, CRAWLSPACE_VIEW picks the view.
#[tauri::command]
fn dev_autostart() -> (Option<String>, Option<String>, Option<String>) {
    (std::env::var("CRAWLSPACE_AUTOSCAN").ok(), std::env::var("CRAWLSPACE_VIEW").ok(), std::env::var("CRAWLSPACE_THEME").ok())
}

#[tauri::command]
fn has_full_disk_access() -> bool {
    // TCC-protected folder; listing fails without Full Disk Access.
    let p = format!("{}/Library/Safari", insights::home());
    std::fs::read_dir(p).is_ok()
}

fn check(t: &Tree, id: u32) -> Result<(), String> {
    if (id as usize) < t.nodes.len() { Ok(()) } else { Err("Unknown item".into()) }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            start_scan,
            cancel_scan,
            node_info,
            children,
            ancestors,
            node_path,
            paths,
            find_path,
            breakdown,
            largest_files,
            hidden_items,
            get_insights,
            app_footprints,
            treemap,
            reveal,
            trash_node,
            open_full_disk_access,
            places,
            has_full_disk_access,
            dev_autostart,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Crawlspace");
}
