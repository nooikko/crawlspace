//! Squarified treemap layout with van Wijk cushion coefficients.
//!
//! Output is a packed little-endian buffer, 40 bytes per leaf rectangle:
//! `x, y, w, h, s1x, s2x, s1y, s2y` as f32, then `id: u32`, `meta: u32` where
//! meta = kind | flags << 8 | aux << 16 | (rest ? 1 << 24 : 0).
//! The frontend shades the cushions per pixel.

use crate::scanner::F_DIR;
use crate::tree::Tree;

pub const RECT_BYTES: usize = 40;
const MAX_RECTS: usize = 400_000;
const HEIGHT: f32 = 0.42;
const SCALE: f32 = 0.82;
const META_REST: u32 = 1 << 24;

#[derive(Clone, Copy)]
struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

struct Ctx<'a> {
    tree: &'a Tree,
    out: Vec<u8>,
    count: usize,
    kids: Vec<(u32, f64)>,
}

pub fn layout(tree: &Tree, root: u32, width: f32, height: f32) -> Vec<u8> {
    let mut ctx = Ctx { tree, out: Vec::with_capacity(64 * 1024), count: 0, kids: Vec::new() };
    if width >= 1.0 && height >= 1.0 && tree.nodes[root as usize].size > 0 {
        let r = R { x: 0.0, y: 0.0, w: width, h: height };
        node(&mut ctx, root, r, [0.0; 4], HEIGHT);
    }
    ctx.out
}

fn add_ridge(s: &mut [f32; 4], r: R, h: f32) {
    if r.w > 0.0 {
        let (x1, x2) = (r.x, r.x + r.w);
        s[0] += 4.0 * h * (x2 + x1) / (x2 - x1);
        s[1] -= 4.0 * h / (x2 - x1);
    }
    if r.h > 0.0 {
        let (y1, y2) = (r.y, r.y + r.h);
        s[2] += 4.0 * h * (y2 + y1) / (y2 - y1);
        s[3] -= 4.0 * h / (y2 - y1);
    }
}

fn emit(ctx: &mut Ctx, id: u32, r: R, s: [f32; 4], rest: bool) {
    let n = &ctx.tree.nodes[id as usize];
    let mut meta = n.kind as u32 | (n.flags as u32) << 8 | (n.aux as u32) << 16;
    if rest {
        meta |= META_REST;
    }
    for v in [r.x, r.y, r.w, r.h, s[0], s[1], s[2], s[3]] {
        ctx.out.extend_from_slice(&v.to_le_bytes());
    }
    ctx.out.extend_from_slice(&id.to_le_bytes());
    ctx.out.extend_from_slice(&meta.to_le_bytes());
    ctx.count += 1;
}

fn node(ctx: &mut Ctx, id: u32, r: R, surface: [f32; 4], h: f32) {
    let mut s = surface;
    add_ridge(&mut s, r, h);
    let n = ctx.tree.nodes[id as usize];
    let leafish = n.flags & F_DIR == 0 || r.w < 3.0 || r.h < 3.0 || ctx.count >= MAX_RECTS;
    if leafish {
        emit(ctx, id, r, s, false);
        return;
    }

    // Collect live, non-empty children, largest first.
    let start = ctx.kids.len();
    let mut total = 0f64;
    for c in ctx.tree.children(id) {
        let sz = ctx.tree.nodes[c as usize].size;
        if sz == 0 {
            continue;
        }
        ctx.kids.push((c, sz as f64));
        total += sz as f64;
    }
    let end = ctx.kids.len();
    if end == start || total <= 0.0 {
        ctx.kids.truncate(start);
        emit(ctx, id, r, s, false);
        return;
    }
    // The stored order only goes stale after something was trashed.
    let kids = &mut ctx.kids[start..end];
    if !kids.is_sorted_by(|a, b| a.1 >= b.1) {
        kids.sort_by(|a, b| b.1.total_cmp(&a.1));
    }
    let scale = (r.w as f64 * r.h as f64) / total;
    for k in &mut ctx.kids[start..end] {
        k.1 *= scale;
    }

    let mut rem = r;
    let mut i = start;
    while i < end {
        // Everything left is sub-pixel: paint it as one "and more" block.
        if ctx.kids[i].1 < 1.5 || rem.w < 1.0 || rem.h < 1.0 {
            emit(ctx, id, rem, s, true);
            break;
        }
        let short = rem.w.min(rem.h) as f64;
        let mut j = i + 1;
        let mut sum = ctx.kids[i].1;
        let mut worst = worst_ratio(ctx.kids[i].1, ctx.kids[i].1, sum, short);
        while j < end {
            let a = ctx.kids[j].1;
            let nsum = sum + a;
            let nworst = worst_ratio(ctx.kids[i].1, a, nsum, short);
            if nworst > worst {
                break;
            }
            sum = nsum;
            worst = nworst;
            j += 1;
        }

        let vertical = rem.w >= rem.h; // row is a column on the left
        let thick = (sum / if vertical { rem.h as f64 } else { rem.w as f64 }) as f32;
        let mut off = 0f32;
        for k in i..j {
            let (cid, a) = ctx.kids[k];
            let len = (a / thick as f64) as f32;
            let cr = if vertical {
                R { x: rem.x, y: rem.y + off, w: thick, h: len }
            } else {
                R { x: rem.x + off, y: rem.y, w: len, h: thick }
            };
            off += len;
            node(ctx, cid, cr, s, h * SCALE);
        }
        if vertical {
            rem.x += thick;
            rem.w -= thick;
        } else {
            rem.y += thick;
            rem.h -= thick;
        }
        i = j;
    }
    ctx.kids.truncate(start);
}

#[inline]
fn worst_ratio(max: f64, min: f64, sum: f64, side: f64) -> f64 {
    let s2 = sum * sum;
    let w2 = side * side;
    (w2 * max / s2).max(s2 / (w2 * min))
}

// ---------------------------------------------------------------------------
// Rasterizer
//
// Response layout (little endian):
//   u32 width, u32 height, u32 leaf_count, u32 reserved
//   leaf_count × { f32 x, f32 y, f32 w, f32 h, u32 id, u32 meta }   (24 bytes)
//   width × height × RGBA8 pixels

pub const KIND_RGB: [[f32; 3]; 9] = [
    [0x7b as f32, 0x83 as f32, 0x94 as f32], // other
    [0x4d as f32, 0x6f as f32, 0xb3 as f32], // video: lapis
    [0x4f as f32, 0x9a as f32, 0x8b as f32], // images: verdigris
    [0x8b as f32, 0x6b as f32, 0xb5 as f32], // audio: amethyst
    [0xc9 as f32, 0xa2 as f32, 0x4b as f32], // archives: ochre
    [0x6e as f32, 0x9f as f32, 0x5a as f32], // code: jade
    [0xc7 as f32, 0x7d as f32, 0x8e as f32], // documents: rose quartz
    [0xa9 as f32, 0x52 as f32, 0x4a as f32], // apps: haematite
    [0x5e as f32, 0x8f as f32, 0xa8 as f32], // data: slate cyan
];
const DIR_RGB: [f32; 3] = [0x6a as f32, 0x70 as f32, 0x7e as f32];

pub enum Highlight {
    None,
    Kind(u8),
    Ext(u16),
}

pub struct RenderOpts {
    pub highlight: Highlight,
    pub dark: bool,
    pub hatch: f32,
}

struct SendPtr(*mut u8);
unsafe impl Send for SendPtr {}
unsafe impl Sync for SendPtr {}

pub fn render(tree: &Tree, root: u32, width: u32, height: u32, opts: &RenderOpts) -> Vec<u8> {
    use rayon::prelude::*;
    let rects = layout(tree, root, width as f32, height as f32);
    let n = rects.len() / RECT_BYTES;
    let header = 16 + n * 24;
    let mut out = vec![0u8; header + (width * height * 4) as usize];
    out[0..4].copy_from_slice(&width.to_le_bytes());
    out[4..8].copy_from_slice(&height.to_le_bytes());
    out[8..12].copy_from_slice(&(n as u32).to_le_bytes());

    let f = |i: usize, k: usize| f32::from_le_bytes(rects[i * RECT_BYTES + k * 4..i * RECT_BYTES + k * 4 + 4].try_into().unwrap());
    let u = |i: usize, k: usize| u32::from_le_bytes(rects[i * RECT_BYTES + k * 4..i * RECT_BYTES + k * 4 + 4].try_into().unwrap());
    for i in 0..n {
        let o = 16 + i * 24;
        out[o..o + 16].copy_from_slice(&rects[i * RECT_BYTES..i * RECT_BYTES + 16]);
        out[o + 16..o + 24].copy_from_slice(&rects[i * RECT_BYTES + 32..i * RECT_BYTES + 40]);
    }

    let bg: [f32; 3] = if opts.dark { [0x16 as f32, 0x1b as f32, 0x26 as f32] } else { [0xe4 as f32, 0xe7 as f32, 0xec as f32] };
    let px = SendPtr(out[header..].as_mut_ptr());
    let px = &px;
    let ext_of = |id: u32| tree.nodes[id as usize].ext;
    // Light from the upper left, as in WinDirStat.
    let (lx, ly, lz) = {
        let (x, y, z) = (-1.0f32, -1.0f32, 10.0f32);
        let len = (x * x + y * y + z * z).sqrt();
        (x / len, y / len, z / len)
    };
    let ambient = if opts.dark { 0.22 } else { 0.30 };
    let hatch = opts.hatch.max(1.0);

    (0..n).into_par_iter().for_each(|i| {
        let (x, y, w, h) = (f(i, 0), f(i, 1), f(i, 2), f(i, 3));
        let (s1x, s2x, s1y, s2y) = (f(i, 4), f(i, 5), f(i, 6), f(i, 7));
        let id = u(i, 8);
        let meta = u(i, 9);
        let kind = (meta & 0xff) as usize;
        let flags = ((meta >> 8) & 0xff) as u8;
        let aux = ((meta >> 16) & 0xff) as u8;
        let rest = meta & META_REST != 0;
        let is_dir = flags & F_DIR != 0;

        let mut base = if rest || is_dir { DIR_RGB } else { KIND_RGB[kind.min(8)] };
        let dim = match opts.highlight {
            Highlight::None => false,
            Highlight::Kind(k) => rest || is_dir || k as usize != kind,
            Highlight::Ext(e) => rest || is_dir || ext_of(id) != e,
        };
        if dim {
            let g = (base[0] + base[1] + base[2]) / 3.0;
            base = [g * 0.45 + bg[0] * 0.55, g * 0.45 + bg[1] * 0.55, g * 0.45 + bg[2] * 0.55];
        }
        let hidden = aux & crate::tree::A_IN_HIDDEN != 0;

        let x0 = x.round().max(0.0) as u32;
        let y0 = y.round().max(0.0) as u32;
        let x1 = ((x + w).round() as u32).min(width);
        let y1 = ((y + h).round() as u32).min(height);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            let ny = -(2.0 * s2y * fy + s1y);
            let row = (py * width) as usize;
            for pxx in x0..x1 {
                let fx = pxx as f32 + 0.5;
                let nx = -(2.0 * s2x * fx + s1x);
                let cosa = (nx * lx + ny * ly + lz) / (nx * nx + ny * ny + 1.0).sqrt();
                let mut k = ambient + (1.0 - ambient) * cosa.max(0.0);
                if rest {
                    k *= 0.8;
                }
                let mut c = [base[0] * k * 1.15, base[1] * k * 1.15, base[2] * k * 1.15];
                if hidden && ((pxx + py) as f32 % (hatch * 6.0)) < hatch * 2.0 {
                    // Buried data: diagonal strata, pressed toward the background.
                    c = [c[0] * 0.42 + bg[0] * 0.58, c[1] * 0.42 + bg[1] * 0.58, c[2] * 0.42 + bg[2] * 0.58];
                }
                let o = (row + pxx as usize) * 4;
                unsafe {
                    let p = px.0.add(o);
                    *p = c[0].clamp(0.0, 255.0) as u8;
                    *p.add(1) = c[1].clamp(0.0, 255.0) as u8;
                    *p.add(2) = c[2].clamp(0.0, 255.0) as u8;
                    *p.add(3) = 255;
                }
            }
        }
    });
    // Fill uncovered pixels (rounding seams, empty roots) with the background.
    for p in out[header..].as_chunks_mut::<4>().0 {
        if p[3] == 0 {
            p[0] = bg[0] as u8;
            p[1] = bg[1] as u8;
            p[2] = bg[2] as u8;
            p[3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scanner::{DirScan, FileRec};

    fn tree(sizes: &[u64]) -> Tree {
        let mut d = DirScan::default();
        d.names = b"f".to_vec();
        for &alloc in sizes {
            d.files.push(FileRec { alloc, logical: alloc, name_off: 0, mtime: 0, name_len: 1, flags: 0 });
        }
        d.size = sizes.iter().sum();
        d.node_count = sizes.len() as u64 + 1;
        Tree::build(d, "/r".into())
    }

    /// Awkward sizes must neither crash nor leave the buffer out of step with
    /// what Treemap.svelte reads, and the blocks must add up to the whole view.
    #[test]
    fn awkward_sizes_fill_the_view() {
        let mut lopsided = vec![1u64 << 50];
        lopsided.extend((0..20_000).map(|i| 4096 * (i % 7)));
        let steps: Vec<u64> = (1..400).map(|i| i * i * i).collect();
        let cases = [vec![], vec![0, 0], vec![1], vec![u64::MAX / 2, 1], lopsided, vec![4096; 20_000], steps];
        for sizes in &cases {
            let t = tree(sizes);
            for (w, h) in [(0, 0), (0, 50), (1, 1), (1, 900), (900, 1), (2, 3), (640, 401)] {
                for hatch in [0.0, 2.0, f32::NAN] {
                    let opts = RenderOpts { highlight: Highlight::Kind(200), dark: false, hatch };
                    let b = render(&t, 0, w, h, &opts);
                    let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
                    let n = u(8) as usize;
                    assert_eq!((u(0), u(4)), (w, h));
                    assert_eq!(b.len(), 16 + n * 24 + (w * h * 4) as usize);
                    if w * h == 0 || t.nodes[0].size == 0 {
                        assert_eq!(n, 0);
                        continue;
                    }
                    let mut area = 0f64;
                    for i in 0..n {
                        let f = |k: usize| f32::from_bits(u(16 + i * 24 + k * 4));
                        let (x, y, rw, rh) = (f(0), f(1), f(2), f(3));
                        assert!(x > -0.5 && y > -0.5 && x + rw < w as f32 + 0.5 && y + rh < h as f32 + 0.5);
                        assert!((u(16 + i * 24 + 16) as usize) < t.nodes.len());
                        area += rw as f64 * rh as f64;
                    }
                    let full = (w * h) as f64;
                    assert!((area - full).abs() < full * 0.01 + 0.01, "{area} of {full}, {} items", sizes.len());
                }
            }
        }
    }
}
