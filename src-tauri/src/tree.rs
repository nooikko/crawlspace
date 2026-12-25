//! Compact preorder arena built from a finished scan.
//!
//! Every node's subtree is the contiguous range `id..node.end`, so subtree
//! aggregations are plain linear scans and siblings are reached by jumping to
//! `end`. Children are stored largest-first.

use rustc_hash::FxHashMap;
use serde::Serialize;

use crate::kinds;
use crate::scanner::{DirScan, F_DELETED, F_DIR, F_HARDLINK, F_HIDDEN, F_PACKAGE, F_SKIPPED};

pub const A_IN_HIDDEN: u8 = 1;
pub const A_IN_PACKAGE: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub size: u64,
    pub name_off: u32,
    pub parent: u32,
    pub end: u32,
    pub files: u32,
    pub mtime: u32,
    pub name_len: u16,
    pub ext: u16,
    pub flags: u8,
    pub aux: u8,
    pub kind: u8,
}

#[derive(Clone)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub names: Vec<u8>,
    pub exts: Vec<String>,
    /// (group, node) for every hard link, sorted. One node per group carries the
    /// size; the rest are `F_HARDLINK` and zero.
    links: Vec<(u32, u32)>,
    pub root_path: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfo {
    pub id: u32,
    pub name: String,
    pub size: u64,
    pub files: u32,
    pub mtime: u32,
    pub is_dir: bool,
    pub hidden: bool,
    pub in_hidden: bool,
    pub package: bool,
    pub denied: bool,
    pub skipped: bool,
    pub cloud: bool,
    pub hardlink: bool,
    pub kind: u8,
    pub ext: String,
    pub has_children: bool,
    pub parent: u32,
    pub end: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtStat {
    pub ext: String,
    pub kind: u8,
    pub bytes: u64,
    pub count: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KindStat {
    pub kind: u8,
    pub name: &'static str,
    pub bytes: u64,
    pub count: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    pub exts: Vec<ExtStat>,
    pub kinds: Vec<KindStat>,
    pub hidden_bytes: u64,
    pub total_bytes: u64,
}

impl Tree {
    pub fn build(root: DirScan, root_path: String) -> Tree {
        let mut b = Builder {
            nodes: Vec::with_capacity(root.node_count as usize),
            names: Vec::with_capacity(root.name_bytes as usize + root_path.len()),
            exts: vec![String::new()],
            ext_map: FxHashMap::default(),
            ext_kind: vec![kinds::KIND_OTHER],
            links: Vec::new(),
        };
        let display = root_path.clone();
        b.push_dir(root, display.as_bytes(), u32::MAX, 0);
        b.links.sort_unstable();
        Tree { nodes: b.nodes, names: b.names, exts: b.exts, links: b.links, root_path }
    }

    #[inline]
    pub fn name(&self, id: u32) -> &str {
        let n = &self.nodes[id as usize];
        let bytes = &self.names[n.name_off as usize..n.name_off as usize + n.name_len as usize];
        std::str::from_utf8(bytes).unwrap_or("�")
    }

    pub fn info(&self, id: u32) -> NodeInfo {
        use crate::scanner::*;
        let n = &self.nodes[id as usize];
        NodeInfo {
            id,
            name: self.name(id).to_string(),
            size: n.size,
            files: n.files,
            mtime: n.mtime,
            is_dir: n.flags & F_DIR != 0,
            hidden: n.flags & F_HIDDEN != 0,
            in_hidden: n.aux & A_IN_HIDDEN != 0,
            package: n.flags & F_PACKAGE != 0,
            denied: n.flags & F_DENIED != 0,
            skipped: n.flags & F_SKIPPED != 0,
            cloud: n.flags & F_CLOUD != 0,
            hardlink: n.flags & F_HARDLINK != 0,
            kind: n.kind,
            ext: self.exts[n.ext as usize].clone(),
            has_children: self.children(id).next().is_some(),
            parent: n.parent,
            end: n.end,
        }
    }

    /// Live (non-deleted) children of `id`, in stored order: largest first as of
    /// the scan.
    pub fn children(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        let end = self.nodes[id as usize].end;
        let mut c = id + 1;
        std::iter::from_fn(move || {
            while c < end {
                let cur = c;
                c = self.nodes[cur as usize].end;
                if self.nodes[cur as usize].flags & F_DELETED == 0 {
                    return Some(cur);
                }
            }
            None
        })
    }

    /// Live children ranked by current size. The stored order goes stale once
    /// something is trashed.
    pub fn children_by_size(&self, id: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self.children(id).collect();
        v.sort_by_key(|&c| std::cmp::Reverse(self.nodes[c as usize].size));
        v
    }

    /// The `limit` largest children and how many there are in all. Goes past
    /// the limit if that's what it takes to reach `include`.
    pub fn children_page(&self, id: u32, limit: usize, include: Option<u32>) -> (Vec<u32>, usize) {
        let mut ids = self.children_by_size(id);
        let total = ids.len();
        let reach = include.and_then(|i| ids.iter().position(|&c| c == i)).map_or(0, |p| p + 1);
        ids.truncate(limit.max(reach));
        (ids, total)
    }

    pub fn path(&self, id: u32) -> String {
        let mut parts = Vec::new();
        let mut cur = id;
        while cur != 0 {
            parts.push(self.name(cur));
            cur = self.nodes[cur as usize].parent;
        }
        let mut s = self.root_path.trim_end_matches('/').to_string();
        for p in parts.iter().rev() {
            s.push('/');
            s.push_str(p);
        }
        if s.is_empty() {
            s.push('/');
        }
        s
    }

    pub fn find(&self, path: &str) -> Option<u32> {
        let root = self.root_path.trim_end_matches('/');
        let rest = if root.is_empty() {
            path.strip_prefix('/')?
        } else {
            let r = path.strip_prefix(root)?;
            if r.is_empty() {
                return Some(0);
            }
            r.strip_prefix('/')?
        };
        let mut cur = 0u32;
        for part in rest.split('/').filter(|p| !p.is_empty()) {
            cur = self.children(cur).find(|&c| self.name(c) == part)?;
        }
        Some(cur)
    }

    /// Iterate live nodes of a subtree in preorder, skipping deleted subtrees.
    pub fn walk(&self, id: u32, mut f: impl FnMut(u32, &Node) -> bool) {
        let end = self.nodes[id as usize].end;
        let mut c = id;
        while c < end {
            let n = &self.nodes[c as usize];
            if n.flags & F_DELETED != 0 {
                c = n.end;
                continue;
            }
            // `f` returns false to skip this node's descendants.
            if f(c, n) {
                c += 1;
            } else {
                c = n.end;
            }
        }
    }

    pub fn breakdown(&self, id: u32) -> Breakdown {
        let mut by_ext: Vec<(u64, u64)> = vec![(0, 0); self.exts.len()];
        let mut by_kind = [(0u64, 0u64); kinds::KIND_NAMES.len()];
        let mut hidden_bytes = 0u64;
        self.walk(id, |_, n| {
            if n.flags & F_DIR == 0 {
                let e = &mut by_ext[n.ext as usize];
                e.0 += n.size;
                e.1 += 1;
                let k = &mut by_kind[n.kind as usize];
                k.0 += n.size;
                k.1 += 1;
                if n.aux & A_IN_HIDDEN != 0 {
                    hidden_bytes += n.size;
                }
            }
            true
        });
        let mut exts: Vec<ExtStat> = by_ext
            .iter()
            .enumerate()
            .filter(|(_, (b, c))| *b > 0 || *c > 0)
            .map(|(i, (b, c))| ExtStat {
                ext: self.exts[i].clone(),
                kind: kinds::classify(&self.exts[i]),
                bytes: *b,
                count: *c,
            })
            .collect();
        exts.sort_unstable_by_key(|a| std::cmp::Reverse(a.bytes));
        exts.truncate(300);
        let mut kinds_out: Vec<KindStat> = by_kind
            .iter()
            .enumerate()
            .filter(|(_, (b, _))| *b > 0)
            .map(|(i, (b, c))| KindStat { kind: i as u8, name: kinds::KIND_NAMES[i], bytes: *b, count: *c })
            .collect();
        kinds_out.sort_unstable_by_key(|a| std::cmp::Reverse(a.bytes));
        Breakdown { exts, kinds: kinds_out, hidden_bytes, total_bytes: self.nodes[id as usize].size }
    }

    pub fn largest_files(&self, id: u32, n: usize, ext: Option<u16>, kind: Option<u8>) -> Vec<u32> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let mut heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::with_capacity(n + 1);
        self.walk(id, |i, node| {
            if node.flags & F_DIR == 0 && ext.is_none_or(|e| e == node.ext) && kind.is_none_or(|k| k == node.kind) {
                if heap.len() < n {
                    heap.push(Reverse((node.size, i)));
                } else if heap.peek().is_some_and(|m| m.0.0 < node.size) {
                    heap.pop();
                    heap.push(Reverse((node.size, i)));
                }
            }
            true
        });
        let mut v: Vec<(u64, u32)> = heap.into_iter().map(|r| r.0).collect();
        v.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
        v.into_iter().map(|x| x.1).collect()
    }

    /// Outermost hidden items in a subtree (a hidden folder hides what's in it).
    pub fn hidden_items(&self, id: u32, n: usize) -> (Vec<u32>, u64, u64) {
        let mut found: Vec<u32> = Vec::new();
        let mut total = 0u64;
        let mut count = 0u64;
        self.walk(id, |i, node| {
            if i != id && node.flags & F_HIDDEN != 0 {
                found.push(i);
                total += node.size;
                count += 1;
                return false;
            }
            true
        });
        found.sort_unstable_by(|a, b| self.nodes[*b as usize].size.cmp(&self.nodes[*a as usize].size));
        found.truncate(n);
        (found, total, count)
    }

    pub fn ext_id(&self, ext: &str) -> Option<u16> {
        self.exts.iter().position(|e| e == ext).map(|p| p as u16)
    }

    /// Remove a node (after it was trashed) and fix up ancestor totals.
    /// Returns how many scanned folders went with it.
    pub fn mark_deleted(&mut self, id: u32) -> u64 {
        let mut dirs = 0;
        self.walk(id, |_, n| {
            dirs += (n.flags & F_DIR != 0 && n.flags & F_SKIPPED == 0) as u64;
            true
        });
        let heirs = self.link_heirs(id);
        let (size, files) = {
            let n = &mut self.nodes[id as usize];
            n.flags |= F_DELETED;
            (n.size, if n.flags & F_DIR != 0 { n.files } else { 1 })
        };
        let mut cur = self.nodes[id as usize].parent;
        while cur != u32::MAX {
            let n = &mut self.nodes[cur as usize];
            n.size = n.size.saturating_sub(size);
            n.files = n.files.saturating_sub(files);
            cur = n.parent;
        }
        for (heir, size) in heirs {
            self.nodes[heir as usize].flags &= !F_HARDLINK;
            let mut cur = heir;
            while cur != u32::MAX {
                let n = &mut self.nodes[cur as usize];
                n.size += size;
                cur = n.parent;
            }
        }
        dirs
    }

    /// Removing the name that carries a hard-linked file's size doesn't remove
    /// the file. These are the names left in the tree that take the size over.
    fn link_heirs(&self, id: u32) -> Vec<(u32, u64)> {
        let gone = id..self.nodes[id as usize].end;
        let live = |mut i: u32| {
            while i != u32::MAX {
                if self.nodes[i as usize].flags & F_DELETED != 0 {
                    return false;
                }
                i = self.nodes[i as usize].parent;
            }
            true
        };
        let mut heirs = Vec::new();
        for names in self.links.chunk_by(|a, b| a.0 == b.0) {
            let Some(&(_, owner)) = names.iter().find(|(_, i)| gone.contains(i) && self.nodes[*i as usize].flags & F_HARDLINK == 0) else {
                continue;
            };
            if !live(owner) {
                continue;
            }
            if let Some(&(_, heir)) = names.iter().find(|(_, i)| !gone.contains(i) && live(*i)) {
                heirs.push((heir, self.nodes[owner as usize].size));
            }
        }
        heirs
    }
}

struct Builder {
    nodes: Vec<Node>,
    names: Vec<u8>,
    exts: Vec<String>,
    ext_map: FxHashMap<Box<[u8]>, u16>,
    ext_kind: Vec<u8>,
    links: Vec<(u32, u32)>,
}

impl Builder {
    fn intern_ext(&mut self, name: &[u8]) -> u16 {
        let Ok(s) = std::str::from_utf8(name) else { return 0 };
        let mut buf = [0u8; 16];
        let Some(len) = kinds::extension(s, &mut buf) else { return 0 };
        let key = &buf[..len];
        if let Some(&id) = self.ext_map.get(key) {
            return id;
        }
        if self.exts.len() >= u16::MAX as usize {
            return 0;
        }
        let id = self.exts.len() as u16;
        let ext = String::from_utf8_lossy(key).into_owned();
        self.ext_kind.push(kinds::classify(&ext));
        self.exts.push(ext);
        self.ext_map.insert(key.into(), id);
        id
    }

    fn push_name(&mut self, name: &[u8]) -> (u32, u16) {
        let off = self.names.len() as u32;
        self.names.extend_from_slice(name);
        (off, name.len().min(u16::MAX as usize) as u16)
    }

    /// Consumes the scan as it goes so the raw results and the arena are
    /// never both fully resident.
    fn push_dir(&mut self, mut d: DirScan, name: &[u8], parent: u32, inherited: u8) {
        let id = self.nodes.len() as u32;
        let mut aux = inherited;
        if d.flags & F_HIDDEN != 0 {
            aux |= A_IN_HIDDEN;
        }
        if d.flags & F_PACKAGE != 0 {
            aux |= A_IN_PACKAGE;
        }
        let (name_off, name_len) = self.push_name(name);
        self.nodes.push(Node {
            size: d.size,
            name_off,
            parent,
            end: 0,
            files: d.file_count.min(u32::MAX as u64) as u32,
            mtime: d.mtime,
            name_len,
            ext: 0,
            flags: d.flags | F_DIR,
            aux,
            kind: if d.flags & F_PACKAGE != 0 { kinds::KIND_APP } else { kinds::KIND_OTHER },
        });

        // Merge files and subdirectories, largest first.
        let mut order: Vec<(u64, u32)> = Vec::with_capacity(d.files.len() + d.dirs.len());
        for (i, f) in d.files.iter().enumerate() {
            order.push((f.alloc, i as u32));
        }
        for (i, sd) in d.dirs.iter().enumerate() {
            order.push((sd.size, i as u32 | 0x8000_0000));
        }
        order.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));

        for (_, tag) in order {
            if tag & 0x8000_0000 != 0 {
                let sd = std::mem::take(&mut d.dirs[(tag & 0x7fff_ffff) as usize]);
                let nm = &d.names[sd.name_off as usize..sd.name_off as usize + sd.name_len as usize];
                self.push_dir(sd, nm, id, aux);
            } else {
                let f = &d.files[tag as usize];
                let nm = &d.names[f.name_off as usize..f.name_off as usize + f.name_len as usize];
                let ext = self.intern_ext(nm);
                let mut faux = aux;
                if f.flags & F_HIDDEN != 0 {
                    faux |= A_IN_HIDDEN;
                }
                let kind = if aux & A_IN_PACKAGE != 0 { kinds::KIND_APP } else { self.ext_kind[ext as usize] };
                let (name_off, name_len) = self.push_name(nm);
                let fid = self.nodes.len() as u32;
                if let Ok(l) = d.links.binary_search_by_key(&tag, |l| l.file) {
                    self.links.push((d.links[l].group, fid));
                }
                self.nodes.push(Node {
                    size: f.alloc,
                    name_off,
                    parent: id,
                    end: fid + 1,
                    files: 1,
                    mtime: f.mtime,
                    name_len,
                    ext,
                    flags: f.flags,
                    aux: faux,
                    kind,
                });
            }
        }
        self.nodes[id as usize].end = self.nodes.len() as u32;
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::{ScanCtx, build_pool, scan_root};

    fn fixture(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("crawlspace-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".hid/deep")).unwrap();
        std::fs::create_dir_all(root.join("vis")).unwrap();
        std::fs::write(root.join(".hid/deep/a.bin"), vec![7u8; 300_000]).unwrap();
        std::fs::write(root.join("vis/b.bin"), vec![7u8; 100_000]).unwrap();
        std::fs::write(root.join(".dotfile"), vec![7u8; 50_000]).unwrap();
        root
    }

    fn build(root: &std::path::Path) -> Tree {
        let p = root.to_str().unwrap();
        let ctx = ScanCtx::new(p);
        let raw = build_pool().install(|| scan_root(&ctx, p));
        Tree::build(raw, p.to_string())
    }

    #[test]
    fn hidden_bytes_only_count_hidden_items() {
        let root = fixture("hidden");
        let t = build(&root);
        let hid = t.find(root.join(".hid").to_str().unwrap()).unwrap();
        let dot = t.find(root.join(".dotfile").to_str().unwrap()).unwrap();
        let vis = t.find(root.join("vis").to_str().unwrap()).unwrap();
        let b = t.breakdown(0);
        let expect = t.nodes[hid as usize].size + t.nodes[dot as usize].size;
        assert!(t.nodes[vis as usize].size > 0);
        assert_eq!(b.hidden_bytes, expect, "visible bytes must not count as hidden");
        assert_eq!(b.total_bytes, expect + t.nodes[vis as usize].size);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn preorder_ranges_and_sorting() {
        let root = fixture("order");
        let t = build(&root);
        for (i, n) in t.nodes.iter().enumerate() {
            assert!(n.end as usize > i && n.end as usize <= t.nodes.len());
            let kids: Vec<u64> = t.children(i as u32).map(|c| t.nodes[c as usize].size).collect();
            assert!(kids.windows(2).all(|w| w[0] >= w[1]), "children sorted largest first");
            let sum: u64 = kids.iter().sum();
            if n.flags & F_DIR != 0 {
                assert_eq!(sum, n.size, "dir size equals sum of children");
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hard_links_always_credit_the_same_name() {
        let root = fixture("links");
        // Many folders, so that a parallel walk doesn't always start with "a".
        for i in 0..40 {
            std::fs::create_dir_all(root.join(format!("d{i:02}/deep"))).unwrap();
        }
        std::fs::write(root.join("d00/deep/one"), vec![7u8; 400_000]).unwrap();
        for i in 1..40 {
            std::fs::hard_link(root.join("d00/deep/one"), root.join(format!("d{i:02}/two"))).unwrap();
        }
        let at = |t: &Tree, p: &str| t.find(root.join(p).to_str().unwrap()).unwrap();
        let size = |t: &Tree, p: &str| t.nodes[at(t, p) as usize].size;
        let sizes = |t: &Tree| (1..40).map(|i| size(t, &format!("d{i:02}"))).collect::<Vec<_>>();
        for _ in 0..20 {
            let t = build(&root);
            assert!(size(&t, "d00") >= 400_000);
            assert!(sizes(&t).iter().all(|&s| s == 0));
            assert_eq!(t.nodes[0].size, t.children(0).map(|c| t.nodes[c as usize].size).sum::<u64>());
        }

        // The file outlives the name that carried its size.
        let mut t = build(&root);
        let (all, one) = (t.nodes[0].size, size(&t, "d00"));
        t.mark_deleted(at(&t, "d00"));
        assert_eq!(t.nodes[0].size, all);
        let mut left = sizes(&t);
        left.sort_unstable();
        assert_eq!((left[37], left[38]), (0, one));
        for i in 1..40 {
            t.mark_deleted(at(&t, &format!("d{i:02}")));
        }
        assert_eq!(t.nodes[0].size, all - one);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn children_page_reaches_the_requested_item() {
        let root = fixture("page");
        let t = build(&root);
        let all = t.children_by_size(0);
        let last = *all.last().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(t.children_page(0, 1, None), (all[..1].to_vec(), 3));
        assert_eq!(t.children_page(0, 1, Some(last)), (all.clone(), 3));
        assert_eq!(t.children_page(0, 2, Some(all[0])), (all[..2].to_vec(), 3));
        assert_eq!(t.children_page(0, 1, Some(u32::MAX)), (all[..1].to_vec(), 3));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn delete_updates_ancestors() {
        let root = fixture("delete");
        let mut t = build(&root);
        let a = t.find(root.join(".hid/deep/a.bin").to_str().unwrap()).unwrap();
        let sz = t.nodes[a as usize].size;
        let before = t.nodes[0].size;
        assert_eq!(t.mark_deleted(a), 0);
        assert_eq!(t.nodes[0].size, before - sz);
        let deep = t.find(root.join(".hid/deep").to_str().unwrap()).unwrap();
        assert_eq!(t.children(deep).count(), 0);
        let hid = t.find(root.join(".hid").to_str().unwrap()).unwrap();
        assert_eq!(t.mark_deleted(hid), 2);
        assert_eq!(t.nodes[0].files, 2);
        let _ = std::fs::remove_dir_all(root);
    }

    /// Trashing a file can leave a folder smaller than its later siblings, or
    /// empty. The views must still rank and draw everything that's left.
    #[test]
    fn delete_keeps_siblings_ranked_and_drawn() {
        let root = fixture("rerank");
        let mut t = build(&root);
        let id = |t: &Tree, p: &str| t.find(root.join(p).to_str().unwrap()).unwrap();
        let (a, hid, vis, dot) = (id(&t, ".hid/deep/a.bin"), id(&t, ".hid"), id(&t, "vis"), id(&t, ".dotfile"));
        assert_eq!(t.children_by_size(0), vec![hid, vis, dot]);
        t.mark_deleted(a);
        assert_eq!(t.children_by_size(0), vec![vis, dot, hid]);

        let rects = crate::treemap::layout(&t, 0, 400.0, 300.0);
        let drawn: Vec<u32> = rects
            .chunks(crate::treemap::RECT_BYTES)
            .map(|r| u32::from_le_bytes(r[32..36].try_into().unwrap()))
            .collect();
        assert_eq!(drawn, vec![id(&t, "vis/b.bin"), dot]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn nested_locations_count_once() {
        let root = fixture("union");
        let t = build(&root);
        let id = |p: &str| t.find(root.join(p).to_str().unwrap()).unwrap();
        let size = |i: u32| t.nodes[i as usize].size;
        let (deep, hid, vis) = (id(".hid/deep"), id(".hid"), id("vis"));
        assert_eq!(crate::insights::union_size(&t, vec![deep, vis, hid]), size(hid) + size(vis));
        assert_eq!(crate::insights::union_size(&t, vec![deep, vis]), size(deep) + size(vis));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn largest_files_filters_by_kind_and_extension() {
        let root = fixture("largest");
        std::fs::write(root.join("vis/clip.mov"), vec![7u8; 20_000]).unwrap();
        let t = build(&root);
        let mov = t.find(root.join("vis/clip.mov").to_str().unwrap()).unwrap();
        assert_eq!(t.largest_files(0, 10, None, None).len(), 4);
        assert_eq!(t.largest_files(0, 10, None, Some(kinds::KIND_VIDEO)), vec![mov]);
        assert_eq!(t.largest_files(0, 10, t.ext_id("mov"), None), vec![mov]);
        let _ = std::fs::remove_dir_all(root);
    }
}
