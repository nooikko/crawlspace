//! How much space deleting an item would really free.
//!
//! Allocated size overstates it: APFS copies share their blocks until one of
//! them is rewritten, and a hard-linked file stays until its last name goes.
//! Asking about both for every file more than doubles the cost of a scan, so
//! this walks a single item, on demand.

use std::os::unix::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use serde::Serialize;

use crate::scanner::{DIR_MNTSTATUS_MNTPT, Fd, VDIR, bulk_entries, no_downloads, open_dir, rd_i32, rd_i64, rd_u32};

const BUF: usize = 64 * 1024;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Reclaim {
    /// Blocks nothing else uses.
    pub min: u64,
    /// The most it can be. Higher than `min` if some blocks may be shared with a
    /// partly rewritten copy: macOS doesn't say with which, or how many.
    /// Neither figure knows about snapshots.
    pub max: u64,
}

/// A file with other names, or with copies that share all of its blocks.
struct Shared {
    inode: u64,
    links: u32,
    alloc: u64,
    private: u64,
    clone_id: u64,
    clones: u32,
}

struct Walk<'a> {
    cancel: &'a AtomicBool,
    deadline: Instant,
    gave_up: AtomicBool,
    min: AtomicU64,
    max: AtomicU64,
    shared: Mutex<Vec<Shared>>,
}

pub fn build_pool() -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .stack_size(16 * 1024 * 1024)
        .thread_name(|i| format!("crawlspace-reclaim-{i}"))
        .start_handler(|_| no_downloads())
        .build()
        .expect("reclaim pool")
}

/// `None` if cancelled, out of time, or the volume can't tell.
pub fn reclaim(pool: &rayon::ThreadPool, path: &str, is_dir: bool, limit: Duration, cancel: &AtomicBool) -> Option<Reclaim> {
    let w = Walk {
        cancel,
        deadline: Instant::now() + limit,
        gave_up: AtomicBool::new(false),
        min: AtomicU64::new(0),
        max: AtomicU64::new(0),
        shared: Mutex::new(Vec::new()),
    };
    if is_dir {
        let dev = std::fs::symlink_metadata(path).ok()?.dev() as i32;
        pool.install(|| w.dir(path.as_bytes(), None, dev));
    } else {
        w.file(path);
    }
    if w.gave_up.into_inner() {
        return None;
    }
    let (min, max) = settle(w.shared.into_inner());
    Some(Reclaim { min: w.min.into_inner() + min, max: w.max.into_inner() + max })
}

/// What the shared files free, given that everything in `files` goes.
fn settle(files: Vec<Shared>) -> (u64, u64) {
    let mut inodes: FxHashMap<u64, (u32, Shared)> = FxHashMap::default();
    for f in files {
        inodes.entry(f.inode).or_insert((0, f)).0 += 1;
    }
    // A name left elsewhere keeps the file, and with it every block.
    let gone: Vec<Shared> = inodes.into_values().filter(|(names, f)| *names >= f.links).map(|(_, f)| f).collect();
    let mut groups: FxHashMap<u64, u32> = FxHashMap::default();
    for f in &gone {
        *groups.entry(f.clone_id).or_default() += 1;
    }
    let (mut min, mut max) = (0, 0);
    for f in &gone {
        min += f.private;
        // Copies share one set of blocks: count it with the first, and only if
        // no copy stays behind.
        let whole = groups.get_mut(&f.clone_id).filter(|n| f.clones <= 1 || **n >= f.clones);
        max += match whole {
            Some(_) if f.clones <= 1 => f.alloc,
            Some(n) => {
                *n = 0;
                f.alloc
            }
            None => f.private,
        };
    }
    (min, max.max(min))
}

fn attrs() -> libc::attrlist {
    let mut al: libc::attrlist = unsafe { std::mem::zeroed() };
    al.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    al.commonattr = libc::ATTR_CMN_RETURNED_ATTRS
        | libc::ATTR_CMN_NAME
        | libc::ATTR_CMN_DEVID
        | libc::ATTR_CMN_OBJTYPE
        | libc::ATTR_CMN_FILEID;
    al.dirattr = libc::ATTR_DIR_MOUNTSTATUS;
    al.fileattr = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE;
    al.forkattr = CMNEXT_PRIVATESIZE | CMNEXT_CLONEID | CMNEXT_CLONE_REFCNT;
    al
}

// From <sys/attr.h>. These go in the `forkattr` field.
const FSOPT_ATTR_CMN_EXTENDED: u32 = 0x20;
const CMNEXT_PRIVATESIZE: u32 = 0x8;
const CMNEXT_CLONEID: u32 = 0x100;
const CMNEXT_CLONE_REFCNT: u32 = 0x1000;

impl Walk<'_> {
    fn stop(&self) -> bool {
        if self.cancel.load(Ordering::Relaxed) || Instant::now() > self.deadline {
            self.gave_up.store(true, Ordering::Relaxed);
        }
        self.gave_up.load(Ordering::Relaxed)
    }

    fn file(&self, path: &str) {
        let mut buf = vec![0u8; 4096];
        let mut al = attrs();
        let ok = std::ffi::CString::new(path).is_ok_and(|c| unsafe {
            libc::getattrlist(
                c.as_ptr(),
                &mut al as *mut _ as *mut libc::c_void,
                buf.as_mut_ptr() as *mut libc::c_void,
                buf.len(),
                FSOPT_ATTR_CMN_EXTENDED | libc::FSOPT_NOFOLLOW,
            ) == 0
        });
        if !ok {
            self.gave_up.store(true, Ordering::Relaxed);
            return;
        }
        let mut shared = Vec::new();
        self.entry(&buf, 0, &mut shared, &mut Vec::new());
        self.shared.lock().append(&mut shared);
    }

    fn dir(&self, name: &[u8], parent: Option<&Fd>, dev: i32) {
        if self.stop() {
            return;
        }
        let fd = match open_dir(name, parent.map(|p| (p, name))) {
            Ok(fd) => fd,
            Err(libc::EMFILE | libc::ENFILE) => return self.gave_up.store(true, Ordering::Relaxed),
            // The scan leaves out what it can't read, so the size shown does too.
            Err(_) => return,
        };
        let mut shared = Vec::new();
        let mut dirs = Vec::new();
        let mut buf = vec![0u8; BUF];
        let listed = bulk_entries(&fd, &mut attrs(), FSOPT_ATTR_CMN_EXTENDED as u64, &mut buf, |e| {
            self.entry(e, dev, &mut shared, &mut dirs)
        });
        drop(buf);
        if matches!(listed, Err(libc::ENOTSUP | libc::EINVAL)) {
            return self.gave_up.store(true, Ordering::Relaxed);
        }
        if !shared.is_empty() {
            self.shared.lock().append(&mut shared);
        }
        dirs.par_iter().for_each(|name: &Vec<u8>| self.dir(name, Some(&fd), dev));
    }

    fn entry(&self, e: &[u8], parent_dev: i32, shared: &mut Vec<Shared>, dirs: &mut Vec<Vec<u8>>) {
        let mut p = 4usize;
        let (common, dirattr, fileattr, ext) = (rd_u32(e, p), rd_u32(e, p + 8), rd_u32(e, p + 12), rd_u32(e, p + 16));
        p += std::mem::size_of::<libc::attribute_set_t>();
        let mut name: &[u8] = b"";
        if common & libc::ATTR_CMN_NAME != 0 {
            let start = (p as isize + rd_i32(e, p) as isize) as usize;
            name = &e[start..start + (rd_u32(e, p + 4) as usize).saturating_sub(1)];
            p += 8;
        }
        let mut dev = 0;
        if common & libc::ATTR_CMN_DEVID != 0 {
            dev = rd_i32(e, p);
            p += 4;
        }
        let mut objtype = 0;
        if common & libc::ATTR_CMN_OBJTYPE != 0 {
            objtype = rd_u32(e, p);
            p += 4;
        }
        let mut inode = 0;
        if common & libc::ATTR_CMN_FILEID != 0 {
            inode = rd_i64(e, p) as u64;
            p += 8;
        }
        if objtype == VDIR {
            // Another volume mounted in here isn't part of what gets deleted. Its
            // mount point still gives the device of the folder underneath.
            let mount = dirattr & libc::ATTR_DIR_MOUNTSTATUS != 0 && rd_u32(e, p) & DIR_MNTSTATUS_MNTPT != 0;
            if dev == parent_dev && !mount {
                dirs.push(name.to_vec());
            }
            return;
        }
        let mut links = 1;
        if fileattr & libc::ATTR_FILE_LINKCOUNT != 0 {
            links = rd_u32(e, p);
            p += 4;
        }
        let mut alloc = 0;
        if fileattr & libc::ATTR_FILE_ALLOCSIZE != 0 {
            alloc = rd_i64(e, p).max(0) as u64;
            p += 8;
        }
        // Volumes without copy-on-write leave these out: nothing is shared.
        let (mut private, mut clone_id, mut clones) = (alloc, 0, 1);
        if ext & CMNEXT_PRIVATESIZE != 0 {
            private = (rd_i64(e, p).max(0) as u64).min(alloc);
            p += 8;
        }
        if ext & CMNEXT_CLONEID != 0 {
            clone_id = rd_i64(e, p) as u64;
            p += 8;
        }
        if ext & CMNEXT_CLONE_REFCNT != 0 {
            clones = rd_u32(e, p);
        }
        if links > 1 || clones > 1 {
            shared.push(Shared { inode, links, alloc, private, clone_id, clones });
        } else {
            self.min.fetch_add(private, Ordering::Relaxed);
            self.max.fetch_add(alloc, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::path::Path;

    const MB: u64 = 1024 * 1024;

    fn write(p: &Path, mb: u64) {
        let data: Vec<u8> = (0..mb * MB).map(|i| (i ^ (i >> 7)) as u8).collect();
        std::fs::write(p, data).unwrap();
        std::fs::File::open(p).unwrap().sync_all().unwrap();
    }

    fn clone(a: &Path, b: &Path) {
        let c = |p: &Path| CString::new(p.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::clonefile(c(a).as_ptr(), c(b).as_ptr(), 0) }, 0, "needs an APFS temp folder");
    }

    #[test]
    fn counts_only_what_nothing_else_holds() {
        let root = std::env::temp_dir().join(format!("crawlspace-test-reclaim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (inside, outside) = (root.join("in"), root.join("out"));
        std::fs::create_dir_all(inside.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let pool = build_pool();
        let go = AtomicBool::new(false);
        let get = |p: &Path| reclaim(&pool, p.to_str().unwrap(), p.is_dir(), Duration::from_secs(20), &go).unwrap();

        write(&inside.join("plain"), 1);
        assert_eq!(get(&inside), Reclaim { min: MB, max: MB });
        assert_eq!(get(&inside.join("plain")), Reclaim { min: MB, max: MB });

        // A copy kept elsewhere holds all the blocks.
        write(&inside.join("copied"), 2);
        clone(&inside.join("copied"), &outside.join("copy"));
        assert_eq!(get(&inside), Reclaim { min: MB, max: MB });
        assert_eq!(get(&inside.join("copied")), Reclaim { min: 0, max: 0 });

        // Copies that go together free their blocks once.
        write(&inside.join("twin"), 4);
        clone(&inside.join("twin"), &inside.join("sub/twin"));
        assert_eq!(get(&inside), Reclaim { min: MB, max: 5 * MB });

        // A hard link frees nothing until its last name goes.
        write(&inside.join("linked"), 8);
        std::fs::hard_link(inside.join("linked"), outside.join("linked")).unwrap();
        assert_eq!(get(&inside), Reclaim { min: MB, max: 5 * MB });
        std::fs::rename(outside.join("linked"), inside.join("sub/linked")).unwrap();
        assert_eq!(get(&inside), Reclaim { min: 9 * MB, max: 13 * MB });

        go.store(true, Ordering::Relaxed);
        assert_eq!(reclaim(&pool, inside.to_str().unwrap(), true, Duration::from_secs(20), &go), None);
        let _ = std::fs::remove_dir_all(root);
    }
}
