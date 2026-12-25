# Releasing

The version lives in `src-tauri/Cargo.toml` and nowhere else.

1. On a branch, change `version` there, run `cargo check` in `src-tauri` so
   `Cargo.lock` follows, and merge that.
2. Tag the merge commit and push the tag:

   ```sh
   git switch main && git pull
   git tag v1.2.3
   git push origin v1.2.3
   ```

The Release workflow checks that the tag matches the version, builds one app for
Apple silicon and Intel, and publishes a GitHub release with the .dmg, its
checksum and notes made from the merged pull requests. A tag with a hyphen, such as
`v1.3.0-beta.1`, becomes a pre-release.

To try the build without publishing, run the workflow by hand from the Actions tab.
The .dmg is attached to the run.

## Signing and notarizing

Without the secrets below, builds are signed ad hoc. They work, but macOS blocks
them until the user approves the app in System Settings, and each update loses its
Full Disk Access grant.

Fixing that takes a paid Apple Developer Program membership and a **Developer ID
Application** certificate. An Apple Development certificate only works on your own
Macs. Add these under Settings › Secrets and variables › Actions:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | The certificate and its key, exported as .p12: `openssl base64 -A -in cert.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | The password chosen for that export |
| `APPLE_API_ISSUER` | Issuer ID, from App Store Connect › Users and Access › Integrations |
| `APPLE_API_KEY` | Key ID of an API key with Developer access |
| `APPLE_API_KEY_P8` | The contents of that key's .p8 file |

The next release picks them up, with no change to the workflow. Then take the
"Opening it the first time" step out of the README.
