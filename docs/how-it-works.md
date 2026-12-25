# How it works

## Why it's fast

Measured on a 14-core Apple silicon Mac, warm cache:

| Scan | Entries | Time |
|---|---|---|
| `~/Library` | 2.0M | 8.4 s (~237k entries/s) |
| A folder of code projects | 11.2M | 47 s |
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
