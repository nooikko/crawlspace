# Contributing

Bug fixes are welcome as pull requests. For a new feature, open an issue first so we
can agree on it before you spend time on it. Questions go in
[Discussions](https://github.com/nooikko/crawlspace/discussions).

## Set up

You need a Mac with macOS 12 or later, and:

- Xcode's command line tools: `xcode-select --install`
- [Rust](https://rustup.rs) 1.90 or later
- Node 22.12 or later, and [pnpm](https://pnpm.io/installation) 10

```sh
git clone https://github.com/nooikko/crawlspace.git
cd crawlspace
pnpm install
pnpm tauri dev
```

The first build takes a few minutes.

To skip the clicking, `CRAWLSPACE_AUTOSCAN=<path>` starts a scan on launch, `CRAWLSPACE_VIEW` picks the
view (`explorer`, `hidden`, `apps`, `largest`), and `CRAWLSPACE_THEME=light|dark` forces a
theme.

Each rebuild changes the app's signature, so macOS may forget its Full Disk Access.
Signing with a stable identity avoids that.

## Check your change

```sh
pnpm check                                  # types
pnpm build                                  # needed once before the Rust checks

cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test --lib
```

If you touched the scanner, compare its speed before and after:

```sh
cargo run --release --example crawlspace-bench -- ~/Library
```

If you changed dependencies, regenerate the notices as described at the top of
`THIRD_PARTY_LICENSES.md`, and check them with
[`cargo deny check`](https://github.com/EmbarkStudios/cargo-deny).

Please don't run `cargo fmt`: the code isn't formatted with it, so your change would
get lost among unrelated edits.

## Send it

Branch from `main`, keep each pull request to one change, and say how you tested it.
CI runs the checks above on Apple silicon and Intel. A bug fix should come with a
test that fails without it, where that's practical.

[How it works](docs/how-it-works.md) explains the design and where things are.
