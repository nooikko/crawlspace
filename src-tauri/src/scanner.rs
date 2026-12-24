//! Parallel filesystem walker built on `getattrlistbulk(2)`.
//!
//! One syscall returns a whole batch of directory entries *with* their
//! attributes (type, flags, allocated size, inode, ...), so we never pay for a
//! per-file `lstat`. Directories fan out over a rayon work-stealing pool.

use std::ffi::CString;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use dashmap::DashSet;
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::Serialize;

pub const F_DIR: u8 = 1;
pub const F_HIDDEN: u8 = 2;
pub const F_PACKAGE: u8 = 4;
pub const F_DENIED: u8 = 8;
pub const F_HARDLINK: u8 = 16;
pub const F_CLOUD: u8 = 32;
pub const F_SKIPPED: u8 = 64;
pub const F_DELETED: u8 = 128;

const UF_HIDDEN: u32 = 0x8000;
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
const SF_DATALESS: u32 = 0x4000_0000;
const VREG: u32 = 1;
const VDIR: u32 = 2;

const BULK_BUF: usize = 256 * 1024;

pub struct FileRec {
    pub alloc: u64,
    pub logical: u64,
    pub name_off: u32,
    pub mtime: u32,
    pub name_len: u16,
    pub flags: u8,
}

/// Result of scanning one directory, owning its children. Names of files and
/// immediate subdirectories live in `names`; `name_off/len` of a `DirScan`
/// index into its *parent's* `names`.
#[derive(Default)]
pub struct DirScan {
    pub names: Vec<u8>,
    pub files: Vec<FileRec>,
    pub dirs: Vec<DirScan>,
    pub size: u64,
    pub logical: u64,
    pub file_count: u64,
    pub node_count: u64,
    /// Total bytes of all names in this subtree (for exact arena sizing).
    pub name_bytes: u64,
    pub name_off: u32,
    pub mtime: u32,
    pub name_len: u16,
    pub flags: u8,
}

/// Folders this close to the scan root get live, running totals that the UI
/// can show while the walk is still in progress.
pub const LIVE_DEPTH: u8 = 3;

pub struct LiveNode {
    pub id: u32,
    pub parent: Option<Arc<LiveNode>>,
    pub name: String,
    pub depth: u8,
    pub bytes: AtomicU64,
    pub files: AtomicU64,
    /// Set once the whole subtree has been walked; `bytes` is then final.
    pub done: AtomicBool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LiveItem {
    pub id: u32,
    pub parent: u32,
    pub name: String,
    pub depth: u8,
    pub bytes: u64,
    pub files: u64,
    pub done: bool,
}

pub struct ScanCtx {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub denied: AtomicU64,
    pub cancel: AtomicBool,
    pub done: AtomicBool,
    pub current: Mutex<String>,
    pub denied_paths: Mutex<Vec<String>>,
    pub started: Instant,
    allowed_devs: Vec<i32>,
    skip_paths: Vec<Vec<u8>>,
    inodes: DashSet<(i32, u64)>,
    live: Mutex<Vec<Arc<LiveNode>>>,
}

impl ScanCtx {
    pub fn new(root: &str) -> Self {
        let (allowed_devs, skip_paths) = mount_policy(root);
        ScanCtx {
            files: AtomicU64::new(0),
            dirs: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            denied: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            done: AtomicBool::new(false),
            current: Mutex::new(String::new()),
            denied_paths: Mutex::new(Vec::new()),
            started: Instant::now(),
            allowed_devs,
            skip_paths,
            inodes: DashSet::new(),
            live: Mutex::new(Vec::new()),
        }
    }

    fn new_live(&self, name: String, parent: Option<Arc<LiveNode>>, depth: u8) -> Arc<LiveNode> {
        let mut v = self.live.lock();
        let n = Arc::new(LiveNode {
            id: v.len() as u32,
            parent,
            name,
            depth,
            bytes: AtomicU64::new(0),
            files: AtomicU64::new(0),
            done: AtomicBool::new(false),
        });
        v.push(n.clone());
        n
    }

    /// The biggest folders found so far, a few levels deep, largest first
    /// within each parent. Sizes keep growing until `done` is set.
    pub fn live_snapshot(&self) -> Vec<LiveItem> {
        let nodes: Vec<Arc<LiveNode>> = self.live.lock().clone();
        let mut kids: rustc_hash::FxHashMap<u32, Vec<usize>> = Default::default();
        for (i, n) in nodes.iter().enumerate() {
            if let Some(p) = &n.parent {
                kids.entry(p.id).or_default().push(i);
            }
        }
        let item = |n: &LiveNode| LiveItem {
            id: n.id,
            parent: n.parent.as_ref().map_or(u32::MAX, |p| p.id),
            name: n.name.clone(),
            depth: n.depth,
            bytes: n.bytes.load(Ordering::Relaxed),
            files: n.files.load(Ordering::Relaxed),
            done: n.done.load(Ordering::Relaxed),
        };
        let mut out = Vec::new();
        let Some(root) = nodes.first() else { return out };
        out.push(item(root));
        let mut frontier = vec![root.id];
        while let Some(pid) = frontier.pop() {
            let Some(list) = kids.get(&pid) else { continue };
            let mut list: Vec<LiveItem> = list.iter().map(|&i| item(&nodes[i])).collect();
            list.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes));
            let keep = match list.first().map(|x| x.depth) {
                Some(1) => 60,
                Some(2) => 20,
                _ => 12,
            };
            list.truncate(keep);
            for it in list {
                if (it.depth as usize) < LIVE_DEPTH as usize {
                    frontier.push(it.id);
                }
                out.push(it);
            }
        }
        out
    }
}

/// Build the thread pool used for scanning.
///
/// Measured on a 14-core M-series machine (warm cache, ~2M entries): 8-10
/// threads ran fastest; 14+ got slower from kernel-side contention in APFS,
/// and 4-6 left throughput on the table. Cold scans are SSD-latency bound and
/// like a few more threads, so we take ~3/4 of the cores. Override with
/// CRAWLSPACE_THREADS.
pub fn build_pool() -> rayon::ThreadPool {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
    let threads = std::env::var("CRAWLSPACE_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or((cores * 3 / 4).clamp(4, 12));
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(16 * 1024 * 1024)
        .thread_name(|i| format!("crawlspace-scan-{i}"))
        .build()
        .expect("scan pool")
}

/// Scan `root` recursively. Must be called from inside the scan pool.
pub fn scan_root(ctx: &ScanCtx, root: &str) -> DirScan {
    let mut path = root.as_bytes().to_vec();
    while path.len() > 1 && path.ends_with(b"/") {
        path.pop();
    }
    raise_fd_limit();
    let (dev, mtime) = stat_dev_mtime(&path).unwrap_or((0, 0));
    let live = ctx.new_live(root.to_string(), None, 0);
    let mut d = scan_dir(ctx, path, None, dev, &live, 0);
    live.done.store(true, Ordering::Relaxed);
    d.mtime = mtime;
    d
}

fn stat_dev_mtime(path: &[u8]) -> Option<(i32, u32)> {
    let c = CString::new(path).ok()?;
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::lstat(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some((st.st_dev, st.st_mtime.clamp(0, u32::MAX as i64) as u32))
}

struct PendingDir {
    name_off: u32,
    name_len: u16,
    flags: u8,
    mtime: u32,
    dev: i32,
}

thread_local! {
    static BUF: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0u8; BULK_BUF]);
}

/// Owned directory fd, closed on drop.
struct Fd(i32);
impl Drop for Fd {
    fn drop(&mut self) {
        unsafe { libc::close(self.0) };
    }
}

/// Open a directory relative to its parent's fd so the kernel doesn't re-walk
/// (and lock) every shared ancestor on each open.
fn open_dir(path: &[u8], at: Option<(&Fd, &[u8])>) -> Result<Fd, i32> {
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    let fd = match at {
        Some((parent, name)) => {
            let c = CString::new(name).map_err(|_| libc::EINVAL)?;
            unsafe { libc::openat(parent.0, c.as_ptr(), flags) }
        }
        None => {
            let c = CString::new(path).map_err(|_| libc::EINVAL)?;
            unsafe { libc::open(c.as_ptr(), flags) }
        }
    };
    if fd < 0 { Err(errno()) } else { Ok(Fd(fd)) }
}

fn raise_fd_limit() {
    unsafe {
        let mut rl: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut rl) == 0 {
            let want = rl.rlim_max.min(24_576);
            if rl.rlim_cur < want {
                rl.rlim_cur = want;
                libc::setrlimit(libc::RLIMIT_NOFILE, &rl);
            }
        }
    }
}

fn scan_dir(
    ctx: &ScanCtx,
    path: Vec<u8>,
    at: Option<(&Fd, &[u8])>,
    dev: i32,
    live: &Arc<LiveNode>,
    depth: u8,
) -> DirScan {
    let mut out = DirScan::default();
    if ctx.cancel.load(Ordering::Relaxed) {
        return out;
    }
    let mut pending: Vec<PendingDir> = Vec::new();

    let opened = open_dir(&path, at).or_else(|e| match (e, at) {
        // Too many open files: fall back to an absolute open.
        (libc::EMFILE, Some(_)) => open_dir(&path, None),
        _ => Err(e),
    });
    let listed = opened.as_ref().map_err(|e| *e).and_then(|fd| {
        BUF.with(|b| {
            let mut buf = b.borrow_mut();
            list_bulk(ctx, fd, dev, &mut buf, &mut out, &mut pending)
        })
    });
    match listed {
        Ok(()) => {}
        Err(libc::ENOTSUP) | Err(libc::EINVAL) => {
            list_fallback(ctx, &path, dev, &mut out, &mut pending);
        }
        Err(_) => {
            out.flags |= F_DENIED;
            let n = ctx.denied.fetch_add(1, Ordering::Relaxed);
            if n < 200 {
                ctx.denied_paths.lock().push(String::from_utf8_lossy(&path).into_owned());
            }
        }
    }

    let nd = ctx.dirs.fetch_add(1, Ordering::Relaxed);
    if nd.is_multiple_of(128)
        && let Some(mut cur) = ctx.current.try_lock() {
            cur.clear();
            cur.push_str(&String::from_utf8_lossy(&path));
        }

    // Vec doubling leaves up to 50% slack in every directory; with millions of
    // directories that adds hundreds of MB at peak.
    out.files.shrink_to_fit();
    out.names.shrink_to_fit();

    let mut file_bytes = 0u64;
    for f in &out.files {
        file_bytes += f.alloc;
        out.logical += f.logical;
    }
    ctx.files.fetch_add(out.files.len() as u64, Ordering::Relaxed);
    ctx.bytes.fetch_add(file_bytes, Ordering::Relaxed);
    // Feed the running totals of every live ancestor (at most LIVE_DEPTH + 1).
    let mut cur = Some(live);
    while let Some(n) = cur {
        n.bytes.fetch_add(file_bytes, Ordering::Relaxed);
        n.files.fetch_add(out.files.len() as u64, Ordering::Relaxed);
        cur = n.parent.as_ref();
    }

    let names = &out.names;
    let fd = opened.ok();
    let fd = fd.as_ref();
    let dirs: Vec<DirScan> = if pending.len() <= 1 {
        pending
            .into_iter()
            .map(|p| descend(ctx, &path, fd, names, p, live, depth))
            .collect()
    } else {
        pending
            .into_par_iter()
            .map(|p| descend(ctx, &path, fd, names, p, live, depth))
            .collect()
    };

    out.size = file_bytes;
    out.file_count = out.files.len() as u64;
    out.node_count = 1 + out.files.len() as u64;
    out.name_bytes = out.names.len() as u64;
    for d in &dirs {
        out.name_bytes += d.name_bytes;
        out.size += d.size;
        out.logical += d.logical;
        out.file_count += d.file_count;
        out.node_count += d.node_count;
    }
    out.dirs = dirs;
    out
}

fn descend(
    ctx: &ScanCtx,
    parent: &[u8],
    parent_fd: Option<&Fd>,
    names: &[u8],
    p: PendingDir,
    live: &Arc<LiveNode>,
    depth: u8,
) -> DirScan {
    let name = &names[p.name_off as usize..p.name_off as usize + p.name_len as usize];
    let mut child = Vec::with_capacity(parent.len() + 1 + name.len());
    child.extend_from_slice(parent);
    if !parent.ends_with(b"/") {
        child.push(b'/');
    }
    child.extend_from_slice(name);

    let skip = p.flags & F_SKIPPED != 0 || ctx.skip_paths.contains(&child);
    let mut d = if skip {
        let mut d = DirScan::default();
        d.node_count = 1;
        d.flags |= F_SKIPPED;
        d
    } else if depth < LIVE_DEPTH {
        let l = ctx.new_live(String::from_utf8_lossy(name).into_owned(), Some(live.clone()), depth + 1);
        let d = scan_dir(ctx, child, parent_fd.map(|f| (f, name)), p.dev, &l, depth + 1);
        l.done.store(true, Ordering::Relaxed);
        d
    } else {
        scan_dir(ctx, child, parent_fd.map(|f| (f, name)), p.dev, live, depth + 1)
    };
    d.name_off = p.name_off;
    d.name_len = p.name_len;
    d.mtime = p.mtime;
    d.flags |= p.flags;
    d
}

#[inline]
fn rd_u32(b: &[u8], p: usize) -> u32 {
    u32::from_ne_bytes(b[p..p + 4].try_into().unwrap())
}
#[inline]
fn rd_i32(b: &[u8], p: usize) -> i32 {
    i32::from_ne_bytes(b[p..p + 4].try_into().unwrap())
}
#[inline]
fn rd_i64(b: &[u8], p: usize) -> i64 {
    i64::from_ne_bytes(b[p..p + 8].try_into().unwrap())
}

fn push_name(names: &mut Vec<u8>, name: &[u8]) -> (u32, u16) {
    let off = names.len() as u32;
    let name = &name[..name.len().min(u16::MAX as usize)];
    names.extend_from_slice(name);
    (off, name.len() as u16)
}

fn list_bulk(
    ctx: &ScanCtx,
    fd: &Fd,
    dev: i32,
    buf: &mut [u8],
    out: &mut DirScan,
    pending: &mut Vec<PendingDir>,
) -> Result<(), i32> {
    let fd = fd.0;
    let mut al: libc::attrlist = unsafe { std::mem::zeroed() };
    al.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    al.commonattr = libc::ATTR_CMN_RETURNED_ATTRS
        | libc::ATTR_CMN_NAME
        | ATTR_CMN_ERROR
        | libc::ATTR_CMN_DEVID
        | libc::ATTR_CMN_OBJTYPE
        | libc::ATTR_CMN_MODTIME
        | libc::ATTR_CMN_FLAGS
        | libc::ATTR_CMN_FILEID;
    al.fileattr = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE | libc::ATTR_FILE_DATALENGTH;

    let mut result = Ok(());
    loop {
        let n = unsafe {
            libc::getattrlistbulk(
                fd,
                &mut al as *mut _ as *mut libc::c_void,
                buf.as_mut_ptr() as *mut libc::c_void,
                buf.len(),
                0,
            )
        };
        if n < 0 {
            let e = errno();
            if e == libc::EINTR {
                continue;
            }
            result = Err(e);
            break;
        }
        if n == 0 {
            break;
        }
        let mut entry = 0usize;
        for _ in 0..n {
            let len = rd_u32(buf, entry) as usize;
            parse_entry(ctx, &buf[entry..entry + len], dev, out, pending);
            entry += len;
        }
    }
    result
}

fn parse_entry(
    ctx: &ScanCtx,
    e: &[u8],
    parent_dev: i32,
    out: &mut DirScan,
    pending: &mut Vec<PendingDir>,
) {
    let mut p = 4usize;
    let common = rd_u32(e, p);
    let fileattr = rd_u32(e, p + 12);
    p += std::mem::size_of::<libc::attribute_set_t>();

    if common & ATTR_CMN_ERROR != 0 {
        let err = rd_u32(e, p);
        p += 4;
        if err != 0 {
            return;
        }
    }
    let mut name: &[u8] = b"";
    if common & libc::ATTR_CMN_NAME != 0 {
        let off = rd_i32(e, p);
        let len = rd_u32(e, p + 4) as usize;
        let start = (p as isize + off as isize) as usize;
        name = &e[start..start + len.saturating_sub(1)];
        p += 8;
    }
    let mut dev = parent_dev;
    if common & libc::ATTR_CMN_DEVID != 0 {
        dev = rd_i32(e, p);
        p += 4;
    }
    let mut objtype = VREG;
    if common & libc::ATTR_CMN_OBJTYPE != 0 {
        objtype = rd_u32(e, p);
        p += 4;
    }
    let mut mtime = 0u32;
    if common & libc::ATTR_CMN_MODTIME != 0 {
        mtime = rd_i64(e, p).clamp(0, u32::MAX as i64) as u32;
        p += 16;
    }
    let mut bsd_flags = 0u32;
    if common & libc::ATTR_CMN_FLAGS != 0 {
        bsd_flags = rd_u32(e, p);
        p += 4;
    }
    let mut fileid = 0u64;
    if common & libc::ATTR_CMN_FILEID != 0 {
        fileid = rd_i64(e, p) as u64;
        p += 8;
    }

    let mut flags = 0u8;
    if name.first() == Some(&b'.') || bsd_flags & UF_HIDDEN != 0 {
        flags |= F_HIDDEN;
    }

    if objtype == VDIR {
        flags |= F_DIR;
        if dev != parent_dev && !ctx.allowed_devs.contains(&dev) {
            flags |= F_SKIPPED;
        }
        if let Ok(s) = std::str::from_utf8(name)
            && crate::kinds::is_package_dir(s) {
                flags |= F_PACKAGE;
            }
        let (name_off, name_len) = push_name(&mut out.names, name);
        pending.push(PendingDir { name_off, name_len, flags, mtime, dev });
        return;
    }

    let mut linkcount = 1u32;
    let mut alloc = 0u64;
    let mut logical = 0u64;
    if fileattr & libc::ATTR_FILE_LINKCOUNT != 0 {
        linkcount = rd_u32(e, p);
        p += 4;
    }
    if fileattr & libc::ATTR_FILE_ALLOCSIZE != 0 {
        alloc = rd_i64(e, p).max(0) as u64;
        p += 8;
    }
    if fileattr & libc::ATTR_FILE_DATALENGTH != 0 {
        logical = rd_i64(e, p).max(0) as u64;
    }
    if bsd_flags & SF_DATALESS != 0 {
        flags |= F_CLOUD;
    }
    if objtype == VREG && linkcount > 1 && !ctx.inodes.insert((dev, fileid)) {
        flags |= F_HARDLINK;
        alloc = 0;
    }
    let (name_off, name_len) = push_name(&mut out.names, name);
    out.files.push(FileRec { alloc, logical, name_off, mtime, name_len, flags });
}

/// Portable path for filesystems that don't support getattrlistbulk.
fn list_fallback(
    ctx: &ScanCtx,
    path: &[u8],
    dev: i32,
    out: &mut DirScan,
    pending: &mut Vec<PendingDir>,
) {
    use std::os::unix::ffi::OsStrExt;
    use std::os::darwin::fs::MetadataExt as _;
    use std::os::unix::fs::MetadataExt;
    let p = std::path::Path::new(std::ffi::OsStr::from_bytes(path));
    let Ok(rd) = std::fs::read_dir(p) else {
        out.flags |= F_DENIED;
        ctx.denied.fetch_add(1, Ordering::Relaxed);
        return;
    };
    for ent in rd.flatten() {
        let Ok(md) = ent.metadata() else { continue };
        let name = ent.file_name();
        let name = name.as_bytes();
        let mut flags = 0u8;
        if name.first() == Some(&b'.') || md.st_flags() & UF_HIDDEN != 0 {
            flags |= F_HIDDEN;
        }
        let mtime = md.mtime().clamp(0, u32::MAX as i64) as u32;
        if md.is_dir() {
            flags |= F_DIR;
            let d = md.dev() as i32;
            if d != dev && !ctx.allowed_devs.contains(&d) {
                flags |= F_SKIPPED;
            }
            let (name_off, name_len) = push_name(&mut out.names, name);
            pending.push(PendingDir { name_off, name_len, flags, mtime, dev: d });
        } else {
            let mut alloc = md.blocks() * 512;
            if md.is_file() && md.nlink() > 1 && !ctx.inodes.insert((md.dev() as i32, md.ino())) {
                flags |= F_HARDLINK;
                alloc = 0;
            }
            let (name_off, name_len) = push_name(&mut out.names, name);
            out.files.push(FileRec { alloc, logical: md.len(), name_off, mtime, name_len, flags });
        }
    }
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO)
}

/// Decide which devices the walk may enter and which paths it must skip.
///
/// On modern macOS the boot disk is several APFS volumes in one container
/// (System, Data, Preboot, VM, ...), stitched together with firmlinks. We allow
/// crossing into any volume of the same container, skip external mounts, and
/// skip `/System/Volumes/Data` when scanning `/` because firmlinks already
/// expose its contents (otherwise everything would be counted twice).
fn mount_policy(root: &str) -> (Vec<i32>, Vec<Vec<u8>>) {
    let mut allowed = Vec::new();
    let mut skip = Vec::new();
    let root_dev = stat_dev_mtime(root.as_bytes()).map(|x| x.0).unwrap_or(0);
    allowed.push(root_dev);

    let mounts = mounts();
    let root_container = mounts
        .iter()
        .find(|m| m.dev == root_dev)
        .filter(|m| m.fstype == "apfs")
        .map(|m| container_of(&m.from));
    if let Some(container) = root_container {
        for m in &mounts {
            if m.fstype == "apfs" && container_of(&m.from) == container && !allowed.contains(&m.dev) {
                allowed.push(m.dev);
            }
        }
    }
    let trimmed = root.trim_end_matches('/');
    if trimmed.is_empty() {
        skip.push(b"/System/Volumes/Data".to_vec());
        skip.push(b"/dev".to_vec());
    }
    (allowed, skip)
}

struct Mount {
    dev: i32,
    from: String,
    fstype: String,
}

fn mounts() -> Vec<Mount> {
    let mut out = Vec::new();
    unsafe {
        let mut buf: *mut libc::statfs = std::ptr::null_mut();
        let n = libc::getmntinfo(&mut buf, libc::MNT_NOWAIT);
        for i in 0..n.max(0) as usize {
            let s = &*buf.add(i);
            let cstr = |a: &[libc::c_char]| {
                std::ffi::CStr::from_ptr(a.as_ptr()).to_string_lossy().into_owned()
            };
            let on = cstr(&s.f_mntonname);
            if let Some((dev, _)) = stat_dev_mtime(on.as_bytes()) {
                out.push(Mount { dev, from: cstr(&s.f_mntfromname), fstype: cstr(&s.f_fstypename) });
            }
        }
    }
    out
}

/// "/dev/disk3s1s1" -> "disk3"
fn container_of(from: &str) -> String {
    let s = from.trim_start_matches("/dev/");
    let digits: String = s
        .trim_start_matches("disk")
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    format!("disk{digits}")
}
