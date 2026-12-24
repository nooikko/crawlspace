# Crawlspace

A WinDirStat-style disk usage explorer for macOS, built with Tauri 2, Rust and Svelte 5.
It's built to show where space goes in the places Finder hides: `~/Library`,
app containers, caches, dotfiles and developer leftovers.

## What it shows

- **Live results while scanning**: the biggest folders three levels deep are
  ranked with running totals while the walk is in progress, so the big
  folders (`~/Library`, `~/dev`, …) are visible within seconds. A folder turns
  solid and shows "Done" once its subtree is fully counted, which makes its
  number final. The full explorer opens when the walk completes.
- **Explorer**: folder tree with share-of-parent bars, a breakdown by kind and
  extension, and a cushion-shaded squarified treemap. Hidden data is drawn
  **hatched**, so you can see how much of a folder you'd never see in Finder.
  Click a block to select it in the tree, double-click to zoom in, right-click
  for Reveal in Finder, Copy path, and Move to Trash.
- **Hidden**: the outermost hidden items (dotfiles, `~/Library`, `UF_HIDDEN`
  folders), largest first.
- **Apps**: everything each app keeps across `Application Support`,
  `Containers`, `Group Containers`, `Caches`, `Logs`, `Preferences`, `WebKit`
  and so on, matched to the app via bundle IDs in `/Applications`.
- **Largest files**: the biggest files under the current view (respects the
  kind or extension highlight).
- **Found in this scan** (sidebar): known space hogs (Xcode DerivedData,
  simulators, DeviceSupport, Docker, npm/pnpm/Yarn/Cargo/Gradle caches,
  Hugging Face, Ollama, iPhone backups, Trash, …) plus every
  `node_modules`, Rust `target`, virtualenv, `.next` and `.git` folder found.

## Why it's fast

Measured on a 14-core Apple silicon Mac, warm cache:

| Scan | Entries | Time |
|---|---|---|
| `~/Library` | 2.0M | 8.4 s (~237k entries/s) |
| `~/dev/auto-apply` | 11.2M | 47 s |
| `~` | 10.9M | 48 s |

Memory: the finished tree costs ~75 bytes per entry (40-byte node plus name
bytes; 151 MB for 2M entries). Peak during the scan-to-tree handoff is about
twice that.

After the scan, building the tree takes ~90 ms for 2M entries. A kind/extension
breakdown takes 7 ms, treemap layout plus rasterization of 74k cushions at
2400×1200 takes 9 + 12 ms, and insights take 7 ms. For comparison, `find -ls`
needs 35 s for `~/Library`, and `du -sk ~` hadn't finished after 5 minutes.

- **`getattrlistbulk(2)`** returns a batch of directory entries *with* type,
  flags, allocated size, inode and link count in one syscall, so there is no
  per-file `lstat`. Attribute fetching is effectively free: requesting sizes or
  not made no measurable difference.
- **`openat` from the parent fd** instead of absolute paths.
- **Rayon work-stealing** across directories, with ~¾ of the cores. On APFS,
  more threads than that got *slower* from kernel-side contention (14 threads:
  11.1 s, 10 threads: 8.9 s, 4 threads: 13.4 s on `~/Library`). Override it
  with `CRAWLSPACE_THREADS`.
- **Live totals are nearly free**: each finished directory adds its bytes to
  at most four shared atomic counters. An interleaved A/B showed no
  measurable cost.
- **Compact preorder arena**: one 40-byte node per entry and a shared name
  pool. Every subtree is the contiguous range `id..end`, so aggregations are
  linear scans and "is X inside Y" is a range check.
- **Treemap rendered in Rust**: squarified layout plus van Wijk cushion
  shading, rasterized in parallel, shipped to the webview as one binary IPC
  buffer (pixels + hit-test table).

Prior art that informed this: [Layland](https://github.com/daformat/layland)
(same syscall/arena/cushion approach in Swift) and Andrew Healey's
[dumac write-up](https://healeycodes.com/optimizing-my-disk-usage-program)
(Rayon over Tokio for `getattrlistbulk` walks).

### Sizes and correctness

- Sizes are **allocated bytes on disk**, not logical length. Sparse files like
  `Docker.raw` therefore show their real footprint.
- Hard links are counted once (by device + inode), always at the same name: the
  first one alphabetically, with a folder's own files before its subfolders.
- Scanning `/` crosses into the other APFS volumes of the boot container
  (Data, Preboot, VM, …) but skips `/System/Volumes/Data` itself, since
  firmlinks already expose it, and skips external drives and network mounts.
- APFS clones share blocks. They aren't de-duplicated, so a cloned file counts
  in full at each location.
- **What deleting frees** can therefore differ from the size. The status bar
  (for the selected item, if it differs) and the Trash dialog work it out for
  that one item, leaving out blocks and hard links that something else still
  uses. It's a range when a copy was partly rewritten, since macOS doesn't say
  how much is still shared, and "up to" the full size if the Trash dialog
  would have to wait longer than 6 seconds. Space held by snapshots isn't taken
  into account.

## Full Disk Access

Without it, macOS hides Mail, Messages, Safari and some app containers; those
folders show up as "No access". Grant it in System Settings › Privacy &
Security › Full Disk Access. The app links straight to that pane. Grants are
tied to the code signature, so ad-hoc-signed dev builds may lose the grant
after a rebuild. Sign with a stable identity if that gets annoying.

## Moving things to the Trash

Items go through Finder, so "Put Back" works. The first time, macOS asks whether
Crawlspace may control Finder. If you say no, the app uses the system's own
Trash call instead, which needs no permission but may leave "Put Back" out. The
space only comes back once you empty the Trash, so the free space shown doesn't
change until then.

Rescanning the same folder keeps your place: view, zoom level, selection and
highlight.

## Development

```sh
pnpm install
pnpm tauri dev                    # run the app
pnpm tauri build                  # .app and .dmg in src-tauri/target/release/bundle
pnpm check                        # svelte-check / TypeScript

cd src-tauri
cargo test --release --lib        # tree/scanner tests
cargo run --release --bin crawlspace-bench -- ~/Library   # headless benchmark
```

Debug hooks: `CRAWLSPACE_AUTOSCAN=<path>` starts a scan on launch, `CRAWLSPACE_VIEW` picks the
view (`explorer`, `hidden`, `apps`, `largest`), `CRAWLSPACE_THEME=light|dark`
forces a theme.

## Layout

```
src-tauri/src/scanner.rs   getattrlistbulk walker, mount policy, hard links
src-tauri/src/tree.rs      preorder arena, queries, breakdowns, tests
src-tauri/src/treemap.rs   squarified layout, cushion rasterizer
src-tauri/src/insights.rs  known locations, folder patterns, per-app footprint
src-tauri/src/lib.rs       Tauri commands and scan lifecycle
src-tauri/Info.plist       usage text for the Finder permission prompt
src/                       Svelte UI
```
