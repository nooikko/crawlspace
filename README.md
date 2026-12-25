# Crawlspace

**See what's filling your Mac, including everything Finder hides.**

<!-- screenshot -->

[![CI](https://github.com/nooikko/crawlspace/actions/workflows/ci.yml/badge.svg)](https://github.com/nooikko/crawlspace/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## What you can do with it

- **Watch the big folders surface within seconds.** Running totals appear while the
  scan is still going, and a home folder with 10.9 million files and folders finishes
  in under a minute on an Apple silicon Mac.
- **See the whole disk at a glance.** Every block in the map is a file, sized by the
  space it takes. Hidden data is hatched, so you can tell what Finder would never
  have shown you.
- **Find out what each app really costs.** Caches, containers, logs and support files
  are added up per app, wherever macOS scattered them.
- **Track down developer leftovers.** Xcode's DerivedData, simulators, Docker,
  package caches, and your projects' `node_modules`, Rust `target` folders and
  virtualenvs.
- **Know what you'll get back before you delete.** Copies and hard links often share
  their space, so the size of a file isn't always what deleting it frees. Crawlspace
  works out the difference before it asks you to confirm.
- **Change your mind.** Items go to the Trash and nothing is erased for good until
  you empty it.
- **Keep it to yourself.** No account, no telemetry, no network requests.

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
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code of conduct](CODE_OF_CONDUCT.md)

Made by [@nooikko](https://github.com/nooikko). [MIT licensed](LICENSE), with
[third-party licenses](THIRD_PARTY_LICENSES.md).
