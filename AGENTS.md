# Crawlspace

A macOS disk usage explorer: Rust scanner and treemap renderer, Svelte 5 UI,
Tauri 2 shell. `docs/how-it-works.md` explains the design and what the sizes
mean; read it before changing how anything is counted.

## Commands

Setup and the checks CI runs are in `CONTRIBUTING.md`. To check a Rust change
quickly, run `cargo test --lib` and `cargo clippy --all-targets` in `src-tauri`.
For the UI, run `pnpm check`.

`pnpm dev` on its own shows an empty shell: every view needs the Rust side, so
use `pnpm tauri dev`. `CRAWLSPACE_AUTOSCAN=<path>`, `CRAWLSPACE_VIEW` and
`CRAWLSPACE_THEME` skip the clicking.

## Things that will bite you

- **This app moves people's files to the Trash.** `trash_node` takes the path the
  user confirmed and refuses if the node no longer matches it. Keep it that way,
  and never delete anything directly.
- **Don't trash real files to test.** It also drives Finder, which raises a
  permission dialog. Test path handling as plain functions, in a temp folder.
- **Never open a visible browser to test the UI.** The windows steal focus from
  whoever is using the Mac. Run it headless, with the Tauri calls mocked.
- **Node ids are positions in one tree.** A rescan makes a new tree, so an id held
  across one points at something else. Hold a path and look it up again, and
  refetch when `app.version` changes.
- **`panic = "abort"` in release.** A panic in a command closes the app. File
  names, sizes and folder contents come from the disk and can be anything.
- **The scanner reads raw kernel buffers.** Attributes arrive in a fixed order,
  and only the ones the volume supports. APFS, HFS+, exFAT and network drives
  differ.
- **Scanning must not download iCloud files** or leave the volume it started on.
- **The scan path is measured.** Compare the `bench` example before and after a change to
  `scanner.rs`.
- **The treemap buffer layout exists twice**: written in `treemap.rs`, read in
  `Treemap.svelte`. The kind colours do too, in `treemap.rs` and
  `src/lib/kinds.ts`. Change both sides together.
- **The code isn't formatted with rustfmt.** Running `cargo fmt` buries a change in
  unrelated edits. Match the lines around yours.
- **Nothing leaves the Mac.** No network requests, no telemetry.

## Dependencies

After changing any, regenerate the license notices as described at the top of
`THIRD_PARTY_LICENSES.md`, and run `cargo deny check` in `src-tauri`. The notices
ship inside the app.

## Releases

`docs/releasing.md`, or `/release` in Claude Code.
