//! Known macOS space hogs, developer leftovers, and per-app data footprints.

use std::collections::BTreeMap;

use rustc_hash::FxHashMap;
use serde::Serialize;

use crate::scanner::F_DIR;
use crate::tree::{A_IN_PACKAGE, Tree};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    pub key: String,
    pub title: String,
    pub group: &'static str,
    pub note: &'static str,
    pub size: u64,
    pub count: u32,
    /// Node ids of the matching locations, largest first (max 50).
    pub nodes: Vec<u32>,
    pub path: String,
}

#[derive(Serialize)]
pub struct InsightReport {
    pub items: Vec<Insight>,
    /// Bytes per group. Locations nested in one another count once, so this can
    /// be less than the sum of the group's items.
    pub groups: BTreeMap<&'static str, u64>,
}

struct Known {
    key: &'static str,
    title: &'static str,
    group: &'static str,
    path: &'static str,
    note: &'static str,
}

const KNOWN: &[Known] = &[
    Known { key: "derived", title: "Xcode DerivedData", group: "Developer", path: "~/Library/Developer/Xcode/DerivedData", note: "Build intermediates. Xcode rebuilds them on demand." },
    Known { key: "simulators", title: "iOS Simulators", group: "Developer", path: "~/Library/Developer/CoreSimulator", note: "Simulator devices and the apps and data on them. `xcrun simctl delete unavailable` removes ones Xcode can no longer run." },
    Known { key: "devicesupport", title: "iOS DeviceSupport", group: "Developer", path: "~/Library/Developer/Xcode/iOS DeviceSupport", note: "Debug symbols for every iOS version you've plugged in. Old versions are safe to delete." },
    Known { key: "archives", title: "Xcode Archives", group: "Developer", path: "~/Library/Developer/Xcode/Archives", note: "Shipped builds. Keep the ones you may need to symbolicate." },
    Known { key: "docker", title: "Docker disk image", group: "Developer", path: "~/Library/Containers/com.docker.docker", note: "The Linux VM disk: images, containers and volumes. Prune with `docker system prune` instead of deleting it." },
    Known { key: "orbstack", title: "OrbStack data", group: "Developer", path: "~/Library/Group Containers/HUAQ24HBR6.dev.orbstack", note: "All your containers, images, volumes and machines." },
    Known { key: "npm", title: "npm cache", group: "Developer", path: "~/.npm", note: "Safe to clear with `npm cache clean --force`." },
    Known { key: "pnpm", title: "pnpm store", group: "Developer", path: "~/Library/pnpm/store", note: "Prune with `pnpm store prune`." },
    Known { key: "yarn", title: "Yarn cache", group: "Developer", path: "~/Library/Caches/Yarn", note: "Safe to clear with `yarn cache clean`." },
    Known { key: "cargo", title: "Cargo registry", group: "Developer", path: "~/.cargo/registry", note: "Downloaded crates. Re-fetched when needed." },
    Known { key: "rustup", title: "Rust toolchains", group: "Developer", path: "~/.rustup", note: "Remove unused toolchains with `rustup toolchain uninstall`." },
    Known { key: "gradle", title: "Gradle caches", group: "Developer", path: "~/.gradle/caches", note: "Dependency and build caches." },
    Known { key: "m2", title: "Maven repository", group: "Developer", path: "~/.m2/repository", note: "Downloaded Java artifacts, plus any you installed locally." },
    Known { key: "gocache", title: "Go module cache", group: "Developer", path: "~/go/pkg", note: "Clear with `go clean -modcache`." },
    Known { key: "ollama", title: "Ollama models", group: "Developer", path: "~/.ollama/models", note: "Local LLM weights. Remove with `ollama rm`." },
    Known { key: "hf", title: "Hugging Face cache", group: "Developer", path: "~/.cache/huggingface", note: "Downloaded models and datasets." },
    Known { key: "dotcache", title: "~/.cache", group: "Caches", path: "~/.cache", note: "Command-line tool caches." },
    Known { key: "usercaches", title: "App caches", group: "Caches", path: "~/Library/Caches", note: "Apps recreate these. Quit an app before clearing its cache." },
    Known { key: "homebrew", title: "Homebrew downloads", group: "Caches", path: "~/Library/Caches/Homebrew", note: "Clear with `brew cleanup --prune=all`." },
    Known { key: "syscaches", title: "System caches", group: "Caches", path: "/Library/Caches", note: "Shared caches. Managed by macOS." },
    Known { key: "logs", title: "Logs", group: "Caches", path: "~/Library/Logs", note: "Diagnostic logs. Usually safe to remove." },
    Known { key: "appsupport", title: "Application Support", group: "App data", path: "~/Library/Application Support", note: "Where most apps keep their data. See the Apps view." },
    Known { key: "containers", title: "App containers", group: "App data", path: "~/Library/Containers", note: "Sandboxed app data, including Mail, Messages and Photos helpers." },
    Known { key: "groupcontainers", title: "Group containers", group: "App data", path: "~/Library/Group Containers", note: "Data shared between an app and its extensions." },
    Known { key: "mail", title: "Mail", group: "App data", path: "~/Library/Mail", note: "Local copies of your mailboxes and attachments." },
    Known { key: "messages", title: "Messages attachments", group: "App data", path: "~/Library/Messages/Attachments", note: "Photos and videos received in Messages." },
    Known { key: "photos", title: "Photos library", group: "App data", path: "~/Pictures/Photos Library.photoslibrary", note: "Turn on Optimize Mac Storage in Photos to keep originals in iCloud." },
    Known { key: "backups", title: "iPhone & iPad backups", group: "Backups", path: "~/Library/Application Support/MobileSync/Backup", note: "Manage in Finder by selecting your device." },
    Known { key: "trash", title: "Trash", group: "Backups", path: "~/.Trash", note: "Empty the Trash to reclaim this space." },
    Known { key: "downloads", title: "Downloads", group: "Backups", path: "~/Downloads", note: "Installers and archives tend to pile up here." },
    Known { key: "swap", title: "Swap & sleep image", group: "System", path: "/System/Volumes/VM", note: "Managed by macOS. Shrinks after a restart." },
    Known { key: "tm", title: "Time Machine local snapshots", group: "System", path: "/System/Volumes/Data/.MobileBackups", note: "Managed by macOS." },
];

struct Pattern {
    key: &'static str,
    title: &'static str,
    note: &'static str,
    /// Matches a directory, given its name and the tree.
    matches: fn(&Tree, u32, &str) -> bool,
}

/// Whether a package manager would put this `node_modules` back: it belongs to a
/// project, not to globally installed tools or an editor extension.
fn reinstallable(t: &Tree, id: u32) -> bool {
    let project = t.nodes[id as usize].parent;
    if project == u32::MAX || !t.children(project).any(|c| t.name(c) == "package.json") {
        return false;
    }
    // ~/.vscode/extensions/<name>, and the same for editors based on it.
    let up = t.nodes[project as usize].parent;
    if up == u32::MAX || t.name(up) != "extensions" {
        return true;
    }
    let editor = t.nodes[up as usize].parent;
    editor == u32::MAX || !t.name(editor).starts_with('.')
}

const PATTERNS: &[Pattern] = &[
    Pattern { key: "node_modules", title: "node_modules folders", note: "Reinstalled by your package manager. Delete ones in projects you no longer touch.", matches: |t, id, n| n == "node_modules" && reinstallable(t, id) },
    Pattern { key: "cargo_target", title: "Rust target folders", note: "Build output. `cargo clean` removes it.", matches: |t, id, n| n == "target" && t.children(id).any(|c| t.name(c) == "CACHEDIR.TAG" || t.name(c) == ".rustc_info.json") },
    Pattern { key: "venv", title: "Python virtualenvs", note: "Recreate from requirements when needed.", matches: |t, id, n| (n == ".venv" || n == "venv" || n == "env") && t.children(id).any(|c| t.name(c) == "pyvenv.cfg") },
    Pattern { key: "pycache", title: "__pycache__ folders", note: "Bytecode caches. Always safe to delete.", matches: |_, _, n| n == "__pycache__" },
    Pattern { key: "next", title: "Next.js build caches", note: "`.next` folders are rebuilt on the next build.", matches: |_, _, n| n == ".next" },
    Pattern { key: "git", title: "Git histories", note: "Repository history. Not junk, but `git gc` can shrink it.", matches: |_, _, n| n == ".git" },
];

pub fn home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".into())
}

fn expand(p: &str, home: &str) -> String {
    match p.strip_prefix('~') {
        Some(rest) => format!("{home}{rest}"),
        None => p.to_string(),
    }
}

/// Bytes covered by a set of nodes, counting nested ones once.
pub fn union_size(tree: &Tree, mut ids: Vec<u32>) -> u64 {
    ids.sort_unstable();
    let (mut total, mut covered) = (0, 0);
    for id in ids {
        if id >= covered {
            let n = &tree.nodes[id as usize];
            total += n.size;
            covered = n.end;
        }
    }
    total
}

pub fn insights(tree: &Tree) -> InsightReport {
    let home = home();
    let mut out = Vec::new();
    let mut members: BTreeMap<&'static str, Vec<u32>> = BTreeMap::new();
    for k in KNOWN {
        let path = expand(k.path, &home);
        // `/System/Volumes/Data/...` is reachable via firmlinks too.
        let id = tree.find(&path).or_else(|| path.strip_prefix("/System/Volumes/Data").and_then(|p| tree.find(p)));
        if let Some(id) = id {
            let size = tree.nodes[id as usize].size;
            if size > 0 {
                members.entry(k.group).or_default().push(id);
                out.push(Insight {
                    key: k.key.into(),
                    title: k.title.into(),
                    group: k.group,
                    note: k.note,
                    size,
                    count: 1,
                    nodes: vec![id],
                    path,
                });
            }
        }
    }

    // One pass over the tree for all folder patterns; a matched folder's
    // subtree is not searched again (nested node_modules count once).
    let mut hits: Vec<Vec<u32>> = vec![Vec::new(); PATTERNS.len()];
    tree.walk(0, |id, n| {
        if n.flags & F_DIR == 0 {
            return false;
        }
        let name = tree.name(id);
        // Deleting part of an app breaks it, and what's in the Trash is already
        // on its way out.
        if n.aux & A_IN_PACKAGE != 0 || name == ".Trash" {
            return false;
        }
        for (pi, p) in PATTERNS.iter().enumerate() {
            if (p.matches)(tree, id, name) {
                hits[pi].push(id);
                return false;
            }
        }
        true
    });
    for (pi, p) in PATTERNS.iter().enumerate() {
        let mut ids = std::mem::take(&mut hits[pi]);
        if ids.is_empty() {
            continue;
        }
        let size: u64 = ids.iter().map(|&i| tree.nodes[i as usize].size).sum();
        let count = ids.len() as u32;
        members.entry("Developer").or_default().extend(&ids);
        ids.sort_unstable_by(|a, b| tree.nodes[*b as usize].size.cmp(&tree.nodes[*a as usize].size));
        ids.truncate(50);
        out.push(Insight {
            key: p.key.into(),
            title: p.title.into(),
            group: "Developer",
            note: p.note,
            size,
            count,
            nodes: ids,
            path: String::new(),
        });
    }
    out.sort_unstable_by_key(|a| std::cmp::Reverse(a.size));
    let groups = members.into_iter().map(|(g, ids)| (g, union_size(tree, ids))).collect();
    InsightReport { items: out, groups }
}

// ---------------------------------------------------------------------------
// Per-app footprint

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPart {
    pub location: &'static str,
    /// File or folder name inside that location.
    pub name: String,
    pub id: u32,
    pub size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFootprint {
    pub name: String,
    pub bundle_id: Option<String>,
    pub app_id: Option<u32>,
    pub app_size: u64,
    pub data_size: u64,
    pub total: u64,
    pub parts: Vec<AppPart>,
}

const LIB_LOCATIONS: &[(&str, &str)] = &[
    ("Application Support", "Application Support"),
    ("Containers", "Containers"),
    ("Group Containers", "Group Containers"),
    ("Caches", "Caches"),
    ("Logs", "Logs"),
    ("Preferences", "Preferences"),
    ("Saved Application State", "Saved state"),
    ("HTTPStorages", "Web storage"),
    ("WebKit", "WebKit"),
    ("Cookies", "Cookies"),
    ("Application Scripts", "Scripts"),
];

struct AppIndex {
    by_bundle: FxHashMap<String, (String, String, String)>, // lowercase bundle id -> (name, path, bundle id)
    by_name: FxHashMap<String, (String, String)>,   // lowercase name -> (bundle id, path)
}

fn read_apps(home: &str) -> AppIndex {
    let mut idx = AppIndex { by_bundle: FxHashMap::default(), by_name: FxHashMap::default() };
    let is_app = |p: &std::path::Path| p.extension().and_then(|x| x.to_str()) == Some("app");
    let list = |d: &std::path::Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    for d in ["/Applications".to_string(), format!("{home}/Applications")] {
        // Some vendors put their apps in a folder of their own.
        let (mut apps, others): (Vec<_>, Vec<_>) = list(d.as_ref()).into_iter().partition(|p| is_app(p));
        apps.extend(others.iter().flat_map(|p| list(p)).filter(|p| is_app(p)));
        for p in apps {
            let Ok(v) = plist::Value::from_file(p.join("Contents/Info.plist")) else { continue };
            let Some(dict) = v.as_dictionary() else { continue };
            let Some(bid) = dict.get("CFBundleIdentifier").and_then(|x| x.as_string()) else { continue };
            let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or(bid).to_string();
            let path = p.to_string_lossy().into_owned();
            idx.by_bundle.insert(bid.to_lowercase(), (name.clone(), path.clone(), bid.to_string()));
            idx.by_name.insert(name.to_lowercase(), (bid.to_string(), path));
        }
    }
    idx
}

fn looks_like_bundle_id(s: &str) -> bool {
    s.matches('.').count() >= 2 && !s.contains(' ')
}

/// Normalise a Library entry name to (display name, bundle id).
fn resolve(raw: &str, idx: &AppIndex) -> (String, Option<String>) {
    let mut s = raw;
    for suf in [".savedState", ".plist", ".binarycookies", ".sharedfilelist"] {
        if let Some(x) = s.strip_suffix(suf) {
            s = x;
        }
    }
    let s = s.strip_prefix("group.").unwrap_or(s);
    // Team-ID prefixed group containers: "UBF8T346G9.Office", "2BUA8C4S2C.com.agilebits".
    let s = match s.split_once('.') {
        Some((pre, rest)) if pre.len() == 10 && pre.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) => rest,
        _ => s,
    };
    // The team ID can come first: "J6S6Q257EK.group.ch.protonvpn.mac".
    let s = s.strip_prefix("group.").unwrap_or(s);
    if looks_like_bundle_id(s) || s.matches('.').count() == 1 {
        let lower = s.to_lowercase();
        // Try the id and progressively shorter prefixes (helpers, extensions).
        let mut probe = lower.as_str();
        loop {
            if let Some((name, _, bid)) = idx.by_bundle.get(probe) {
                return (name.clone(), Some(bid.clone()));
            }
            match probe.rfind('.') {
                Some(p) if probe[..p].contains('.') => probe = &probe[..p],
                _ => break,
            }
        }
        if looks_like_bundle_id(s) {
            return (s.to_string(), Some(s.to_string()));
        }
    }
    if let Some((bid, _)) = idx.by_name.get(&s.to_lowercase()) {
        let name = idx.by_bundle.get(&bid.to_lowercase()).map(|x| x.0.clone()).unwrap_or_else(|| s.to_string());
        return (name, Some(bid.clone()));
    }
    (s.to_string(), None)
}

pub fn app_footprints(tree: &Tree) -> Option<Vec<AppFootprint>> {
    let home = home();
    let lib = tree.find(&format!("{home}/Library"))?;
    let idx = read_apps(&home);
    let mut map: FxHashMap<String, AppFootprint> = FxHashMap::default();

    for (dir, label) in LIB_LOCATIONS {
        let Some(loc) = tree.children(lib).find(|&c| tree.name(c) == *dir) else { continue };
        for c in tree.children(loc) {
            let size = tree.nodes[c as usize].size;
            if size == 0 {
                continue;
            }
            let (name, bid) = resolve(tree.name(c), &idx);
            let key = name.to_lowercase();
            let e = map.entry(key).or_insert_with(|| AppFootprint {
                name: name.clone(),
                bundle_id: None,
                app_id: None,
                app_size: 0,
                data_size: 0,
                total: 0,
                parts: Vec::new(),
            });
            if e.bundle_id.is_none() {
                e.bundle_id = bid;
            }
            e.data_size += size;
            e.parts.push(AppPart { location: label, name: tree.name(c).to_string(), id: c, size });
        }
    }

    // Attach installed bundles when /Applications is part of the scan.
    for (name, path, _) in idx.by_bundle.values() {
        let Some(id) = tree.find(path) else { continue };
        let key = name.to_lowercase();
        let e = map.entry(key).or_insert_with(|| AppFootprint {
            name: name.clone(),
            bundle_id: None,
            app_id: None,
            app_size: 0,
            data_size: 0,
            total: 0,
            parts: Vec::new(),
        });
        e.app_id = Some(id);
        e.app_size = tree.nodes[id as usize].size;
    }

    let mut v: Vec<AppFootprint> = map
        .into_values()
        .map(|mut a| {
            a.total = a.app_size + a.data_size;
            a.parts.sort_unstable_by_key(|x| std::cmp::Reverse(x.size));
            a
        })
        .filter(|a| a.total > 0)
        .collect();
    v.sort_unstable_by_key(|a| std::cmp::Reverse(a.total));
    v.truncate(400);
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::{ScanCtx, build_pool, scan_root};

    /// Scan a temp folder holding `files`, then pretend it was at `at`.
    fn tree(name: &str, files: &[&str], at: &str) -> Tree {
        let root = std::env::temp_dir().join(format!("crawlspace-ins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for f in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![7u8; 20_000]).unwrap();
        }
        let p = root.to_str().unwrap();
        let ctx = ScanCtx::new(p);
        let t = Tree::build(build_pool().install(|| scan_root(&ctx, p)), at.to_string());
        let _ = std::fs::remove_dir_all(&root);
        t
    }

    fn found(t: &Tree, key: &str) -> Vec<String> {
        let items = insights(t).items;
        let mut v: Vec<String> = items.iter().filter(|i| i.key == key).flat_map(|i| &i.nodes).map(|&n| t.path(n)).collect();
        v.sort();
        v
    }

    #[test]
    fn patterns_skip_folders_nothing_would_rebuild() {
        let t = tree(
            "patterns",
            &[
                "proj/package.json",
                "proj/node_modules/a/index.js",
                "proj/__pycache__/a.pyc",
                "Foo.app/Contents/Resources/app/package.json",
                "Foo.app/Contents/Resources/app/node_modules/a/index.js",
                "Foo.app/Contents/Resources/__pycache__/a.pyc",
                "lib/node_modules/npm/index.js",
                ".vscode/extensions/x/package.json",
                ".vscode/extensions/x/node_modules/a/index.js",
                ".Trash/old/package.json",
                ".Trash/old/node_modules/a/index.js",
            ],
            "/r",
        );
        assert_eq!(found(&t, "node_modules"), ["/r/proj/node_modules"]);
        assert_eq!(found(&t, "pycache"), ["/r/proj/__pycache__"]);
    }

    /// These folders also hold credentials and settings.
    #[test]
    fn caches_leave_credentials_out() {
        let home = home();
        let t = tree(
            "creds",
            &[
                ".gradle/gradle.properties",
                ".gradle/caches/a.jar",
                ".m2/settings.xml",
                ".m2/repository/a.jar",
                ".ollama/id_ed25519",
                ".ollama/models/blob",
            ],
            &home,
        );
        assert_eq!(found(&t, "gradle"), [format!("{home}/.gradle/caches")]);
        assert_eq!(found(&t, "m2"), [format!("{home}/.m2/repository")]);
        assert_eq!(found(&t, "ollama"), [format!("{home}/.ollama/models")]);
    }

    #[test]
    fn library_entries_match_their_own_app() {
        let mut idx = AppIndex { by_bundle: FxHashMap::default(), by_name: FxHashMap::default() };
        for (name, bid) in [("Foo", "com.foo.bar"), ("VPN", "ch.vpn.mac")] {
            idx.by_bundle.insert(bid.into(), (name.into(), String::new(), bid.into()));
        }
        let app = |raw: &str| resolve(raw, &idx).0;
        assert_eq!(app("com.foo.bar.helper.plist"), "Foo");
        assert_eq!(app("com.foo.barbaz"), "com.foo.barbaz");
        assert_eq!(app("com.foo"), "com.foo");
        assert_eq!(app("group.ch.vpn.mac"), "VPN");
        assert_eq!(app("J6S6Q257EK.ch.vpn.mac"), "VPN");
        assert_eq!(app("group.J6S6Q257EK.ch.vpn.mac"), "VPN");
        assert_eq!(app("J6S6Q257EK.group.ch.vpn.mac"), "VPN");
    }

    #[test]
    fn finds_apps_in_vendor_folders_and_survives_bad_plists() {
        let home = std::env::temp_dir().join(format!("crawlspace-ins-apps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let plist = |app: &str, text: &str| {
            let d = home.join("Applications").join(app).join("Contents");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("Info.plist"), text).unwrap();
        };
        let id = |v: &str| format!("<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key>{v}</dict></plist>");
        plist("Vendor 2026/Paint.app", &id("<string>test.crawlspace.Paint</string>"));
        plist("Number.app", &id("<integer>3</integer>"));
        plist("Array.app", "<plist version=\"1.0\"><array/></plist>");
        plist("Cut.app", "<plist version=\"1.0\"><dict><key>CFB");
        plist("Empty.app", "");
        plist("Binary.app", "bplist00\u{1}\u{2}");
        let idx = read_apps(home.to_str().unwrap());
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(idx.by_bundle.get("test.crawlspace.paint").map(|a| a.0.as_str()), Some("Paint"));
        for bad in ["number", "array", "cut", "empty", "binary"] {
            assert!(!idx.by_name.contains_key(bad));
        }
    }
}
