//! Headless scan benchmark: `cargo run --release --example crawlspace-bench -- <path>`
use std::time::Instant;

use crawlspace_lib::{insights, run_scan, scanner, treemap};

fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| std::env::var("HOME").unwrap());
    let pool = scanner::build_pool();
    let ctx = scanner::ScanCtx::new(&root);
    let (tree, s) = run_scan(&pool, &ctx, &root);
    println!("peak after build: {} MB, arena {} MB", peak_mb(), (tree.nodes.capacity() * std::mem::size_of::<crawlspace_lib::tree::Node>() + tree.names.capacity()) / 1_000_000);
    println!(
        "{}: {} files, {} dirs, {:.2} GB on disk ({:.2} GB logical), {} unreadable",
        s.root,
        s.files,
        s.dirs,
        s.bytes as f64 / 1e9,
        s.logical as f64 / 1e9,
        s.denied
    );
    println!(
        "scan {} ms ({:.0} entries/s), build {} ms, {} threads",
        s.scan_ms,
        s.nodes as f64 / (s.scan_ms.max(1) as f64 / 1000.0),
        s.build_ms,
        pool.current_num_threads()
    );
    let t = Instant::now();
    let b = tree.breakdown(0);
    println!("breakdown {} ms ({} exts), hidden {:.2} GB of {:.2} GB", t.elapsed().as_millis(), b.exts.len(), b.hidden_bytes as f64 / 1e9, b.total_bytes as f64 / 1e9);
    for c in tree.children(0).take(6) {
        let n = &tree.nodes[c as usize];
        println!("  child {:<24} {:>8.2} GB flags={:#04x} aux={}", tree.name(c), n.size as f64 / 1e9, n.flags, n.aux);
    }
    let t = Instant::now();
    let tm = treemap::layout(&tree, 0, 2400.0, 1200.0);
    println!("treemap {} ms ({} rects)", t.elapsed().as_millis(), tm.len() / treemap::RECT_BYTES);
    let t = Instant::now();
    let opts = treemap::RenderOpts { highlight: treemap::Highlight::None, dark: true, hatch: 2.0 };
    let img = pool.install(|| treemap::render(&tree, 0, 2400, 1200, &opts));
    println!("treemap render {} ms ({} bytes)", t.elapsed().as_millis(), img.len());
    let t = Instant::now();
    let ins = insights::insights(&tree);
    println!("insights {} ms", t.elapsed().as_millis());
    for i in ins.items.iter().take(12) {
        println!("  {:>10.2} GB  {} ({})", i.size as f64 / 1e9, i.title, i.count);
    }
    let t = Instant::now();
    let apps = insights::app_footprints(&tree);
    println!("apps {} ms", t.elapsed().as_millis());
    for a in apps.unwrap_or_default().iter().take(8) {
        println!("  {:>10.2} GB  {} {:?}", a.total as f64 / 1e9, a.name, a.bundle_id);
    }
    let (h, total, count) = tree.hidden_items(0, 5);
    println!("hidden: {} items, {:.2} GB", count, total as f64 / 1e9);
    for i in h {
        println!("  {:>10.2} GB  {}", tree.nodes[i as usize].size as f64 / 1e9, tree.path(i));
    }
    println!("node mem ~{} MB", tree.nodes.len() * std::mem::size_of::<crawlspace_lib::tree::Node>() / 1_000_000 + tree.names.len() / 1_000_000);
}

fn peak_mb() -> u64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    ru.ru_maxrss as u64 / 1_000_000
}
