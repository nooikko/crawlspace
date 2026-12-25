<div align="center">

<img src="docs/images/icon.png" width="112" alt="">

# Crawlspace

**See what's filling your Mac, including everything Finder hides.**

[![CI](https://github.com/nooikko/crawlspace/actions/workflows/ci.yml/badge.svg)](https://github.com/nooikko/crawlspace/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

[Download](https://github.com/nooikko/crawlspace/releases/latest) ·
[Get started](#get-started) ·
[How it works](docs/how-it-works.md)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/explorer-dark.webp">
  <img src="docs/images/explorer-light.webp" alt="The Explorer view: a folder list with sizes above a colored map in which every block is a file. The Library folder is selected and hatched because Finder hides it.">
</picture>

Crawlspace scans a disk or folder and shows where the space went. A home folder with
10.9 million files and folders takes under a minute on an Apple silicon Mac, and the
big folders surface within seconds.

- **The whole disk at a glance.** Every block in the map is a file, sized by the space
  it takes and colored by kind.
- **Developer leftovers, found for you.** Xcode's DerivedData, simulators, Docker,
  package caches, and your projects' `node_modules`, Rust `target` folders and
  virtualenvs.
- **What you'll really get back.** Copies and hard links often share their space.
  Crawlspace works out what deleting something frees before it asks you to confirm.
- **Room to change your mind.** Items go to the Trash, and nothing is erased for good
  until you empty it.
- **Nothing leaves your Mac.** No account, no telemetry, no network requests.

### See what Finder won't show you

Dotfiles, your Library folder and anything else marked invisible, largest first. In the
map, hidden data is hatched.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/hidden-dark.webp">
  <img src="docs/images/hidden-light.webp" alt="The Hidden view: the Library folder, .ollama, .cache and other hidden items listed by size.">
</picture>

### Find out what each app really costs

Caches, containers, logs and support files are added up per app, wherever macOS
scattered them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/apps-dark.webp">
  <img src="docs/images/apps-light.webp" alt="The Apps view: each app with a bar split into the app itself, its support files, containers and caches.">
</picture>

<sub>Screenshots show a made-up home folder.</sub>

## Get started

You need macOS 12 or later, on Apple silicon or Intel.

1. Download the .dmg from the [latest release](https://github.com/nooikko/crawlspace/releases/latest)
   and drag Crawlspace to Applications.
2. **Opening it the first time:** the app isn't notarized by Apple yet, so macOS
   blocks it. Try to open it once, then go to System Settings › Privacy & Security and
   click **Open Anyway**.
3. Pick a disk or folder to scan.

### Full Disk Access

Without it, macOS hides Mail, Messages, Safari and some app containers; those
folders show up as "No access". Grant it in System Settings › Privacy &
Security › Full Disk Access. The app links straight to that pane. You may have to
grant it again after installing an update.

### Moving things to the Trash

Items go through Finder, so "Put Back" works. The first time, macOS asks whether
Crawlspace may control Finder. If you say no, the app uses the system's own
Trash call instead, which needs no permission but may leave "Put Back" out. It
also does that on other drives. The space only comes back once you empty the Trash.

### Build it yourself

With [Rust](https://rustup.rs) 1.90+, Node 22.12+, pnpm 10 and Xcode's command line
tools:

```sh
git clone https://github.com/nooikko/crawlspace.git
cd crawlspace
pnpm install
pnpm tauri build --bundles app
open "src-tauri/target/release/bundle/macos/Crawlspace.app"
```

## More

- [How it works](docs/how-it-works.md): why it's fast, and exactly what the sizes mean
- [Ask a question](https://github.com/nooikko/crawlspace/discussions) or
  [report a bug](https://github.com/nooikko/crawlspace/issues/new/choose)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

Made by [@nooikko](https://github.com/nooikko). [MIT licensed](LICENSE), with
[third-party licenses](THIRD_PARTY_LICENSES.md).
