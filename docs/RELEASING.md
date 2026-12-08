# Releasing Method Storyteller

A release is a version tag, `v<version>`, on `main`. Pushing it starts
[`.github/workflows/release.yml`](../.github/workflows/release.yml), which checks the tag
against the version, builds and packages every platform, signs and notarizes the Mac build,
checks the result, and drafts a GitHub Release. **Nothing is published by the
workflow.** A person checks the draft and publishes it.

Every release also follows the suite's shared checklist,
[RELEASE-CHECKLIST.md](https://github.com/method-production-suite/.github/blob/main/RELEASE-CHECKLIST.md)
in the org `.github` repository. This page adds Storyteller's own commands.

## The version

The version lives in one place: `version` under `[workspace.package]` in the root
`Cargo.toml`. Every crate inherits it; the macOS bundle, the Linux package and the Windows
installer read it at packaging time.

```bash
cargo xtask version            # print it
```

Versions are `MAJOR.MINOR.PATCH`, optionally `-PRERELEASE` (`0.2.0-beta.1`). Before 1.0: a
minor bump when a release lets people do something new, a patch bump otherwise. A
prerelease is drafted as a GitHub prerelease.

## Crate ages and pinned revisions

A release and a rehearsal build only crates at least 14 days old, apart from the security fixes
and owner's overrides in `scripts/crate-age-exceptions.txt`. The check,
`scripts/check-crate-ages.py`, is the suite's shared one: change it in method-libs, never here.

craft-libs and method-libs come from git at one pinned commit each. Moving a `rev` in
`Cargo.toml` means changing the same commit in `scripts/crate-age-git-allow.txt`, or the check
refuses it.

## Release notes

Every version has `docs/releases/<version>.md`, written for people who write scripts: the
voice, the shape and the skeleton are in [release-notes-template.md](release-notes-template.md)
(what's new, fixed, not there yet, who helped). The workflow uses it as the draft's
description, and refuses to build a tag whose notes are missing or still hold a `{{...}}`
placeholder.

## The installers

Every installer has a version-free name, so `releases/latest/download/<file>` links on the
website and in the README never go stale:

| File | Platform | How it is made |
|---|---|---|
| `Method-Storyteller-macOS.dmg` | macOS 11 or later, one universal app for Apple silicon and Intel | `cargo xtask bundle-macos --target universal-apple-darwin`, then `scripts/release/sign-mac.sh` |
| `Method-Storyteller-windows-x64-setup.exe` | Windows 10 or later, x64 | `cargo xtask package-windows` (Inno Setup 6) |
| `Method-Storyteller-linux-amd64.deb` | Debian and Ubuntu, x86_64 | `cargo xtask package-linux` (`dpkg-deb`) |
| `Method-Storyteller-linux-x86_64.AppImage` | Other Linux, x86_64 | `cargo xtask package-linux --appimagetool <path> --runtime <path>` |
| `SHA256SUMS` | | `scripts/release/sign-update.sh`: one line per file of the release (installers, the updater archive and its signature, `latest.json`) |
| `SHA256SUMS.minisig` | | the same script: `SHA256SUMS` signed with the update key; check it with `minisign -Vm SHA256SUMS -P <the public key>`. Required: without the update key nothing is drafted |

The packaging code is `xtask/src/package.rs`; the files it reads are in `packaging/`:
`macos/Info.plist` (bundle id `com.methodstoryteller.desktop`, display name "Method
Storyteller", executable `method-storyteller-app`; `{{VERSION}}` is filled in),
`windows/method-storyteller.iss`, `linux/method-storyteller.desktop`, and `icons/`.

The scripts in `scripts/release/` are the suite's: change them in
[method-libs](https://github.com/method-production-suite/method-libs#the-release-scripts), never
here, then copy them and move the commit in `ci.yml` that they are compared with. Storyteller's own part
is `scripts/release/values.json`. It lists every file in the Mac app and every file of a
release, and a release with one more or one fewer stops: a file added to the bundle goes there too.

Everything lands in `bundle/<platform>/` in the build folder: `target/`, or on the suite's
Macs the shared cache `~/.cache/method-target/method-storyteller/main` (one folder per checkout), which every local cargo
command names with `CARGO_TARGET_DIR` (xtask asks cargo where it is, never assumes `./target`).

### Try the Mac app locally

On a Mac, unsigned (ad-hoc signed, as every local build is). `universal-apple-darwin` builds
both slices (`rustup target add aarch64-apple-darwin x86_64-apple-darwin` once) and joins them
with `lipo`, as the release does; `aarch64-apple-darwin` alone is quicker for a look:

```bash
cargo xtask bundle-macos --target universal-apple-darwin
open "$CARGO_TARGET_DIR/bundle/macos/Method Storyteller.app"   # or target/ without it
cargo xtask dmg-macos           # optional: the disk image, from the bundle above
```

`--sign "<Developer ID Application identity>"` signs with the hardened runtime and a secure
timestamp instead, ready to notarize; `--no-build` packages the binary already in
the build folder.

### The icon

The app icon and the document icons are drawn from the mark by `scripts/make-icons.py`
(docs/BRAND.md says how). After the mark changes, run `python3 scripts/make-brand.py`, then
`python3 scripts/make-icons.py` on a Mac; it remakes everything in `packaging/icons/`.
Commit them together.

## Cutting a release

From an up-to-date `main` with a clean tree (`0.2.0` stands for the new version):

1. Work through "Before the tag" in the shared checklist: version, green checks, pictures,
   notes, helpers, README. Retake the pictures with `cargo xtask screens` (offscreen; the
   terminal picture needs Chrome) and compare them with the committed ones before committing.
2. Bump `version` in the root `Cargo.toml`, run `cargo check --workspace` so `Cargo.lock`
   follows, and write `docs/releases/0.2.0.md` from the skeleton.
3. `cargo xtask ci`, and the Intel slice under Rosetta on an Apple silicon Mac:
   `cargo test --locked --workspace --target x86_64-apple-darwin`, then `arch -x86_64
   "$CARGO_TARGET_DIR/x86_64-apple-darwin/debug/method-storyteller" --version` and one headless launch
   of the app. Open a pull request with those changes (MReview reviews it). Merge it when
   it is approved and green.
4. Rehearse: Actions > release > Run workflow on `main`. It builds,
   signs, notarizes and checks the merge commit exactly as a release would, and drafts
   nothing. It runs no tests, so also run Actions > full > Run workflow on `main`, the same
   commit: the tests on macOS, Windows and Linux (0.7.0 found this). Wait for both to be green.
5. Tag the rehearsed commit and push the tag, **with the owner's approval** (one yes covers
   the tag and publishing). Run each as its own command:

   ```bash
   git switch main && git pull --ff-only
   git tag -a v0.2.0 -m "Method Storyteller 0.2.0"
   git push origin v0.2.0
   ```

6. Watch the `release` workflow. When it is green, the draft release is on the Releases
   page. Check it (below), report to the coordinator, then publish it unless the owner has
   said stop. A failed check stops it.

**A pushed tag is permanent.** People download from it and the workflow has built from it.
Never move, delete or force-push a public tag: fix a problem with the next patch version.

To rebuild an existing tag's draft (a runner failed, say), run the workflow by hand
(Actions > release > Run workflow, with the tag chosen under "Use workflow from"). It refreshes
the files and the notes of a draft and refuses a release that is already published. It runs the
tag's own workflow, so this works for tags after 0.9.0.

## Before publishing the draft

- Download `Method-Storyteller-macOS.dmg` on a Mac, drag the app to
  Applications and open it. Signed and notarized, it opens without a warning; check with
  `spctl --assess --type execute --verbose=4 "/Applications/Method Storyteller.app"`
  (`accepted`, source Notarized Developer ID). `lipo -archs` on the app's binary says
  exactly `x86_64 arm64`, and `arch -x86_64` runs it with `--version` under Rosetta.
- Open an invented sample script, type a scene, save it, reopen it.
- Where you can, install the Windows setup and the `.deb` or AppImage and do the same; the
  README's platform table says which were tested.
- Check the four installer names are version-free and `SHA256SUMS` lists every file of the
  release (exactly one checksum file, under exactly that name), and that
  `SHA256SUMS.minisig` verifies it against the app's public key.
- Check the updater files are there: `Method-Storyteller_<version>_universal.app.tar.gz`, its
  `.sig`, and `latest.json` naming this version with `darwin-aarch64` and `darwin-x86_64`
  entries, both for that one archive. The workflow has already installed it with the app's own
  updater. Once the draft is published,
  `releases/latest/download/latest.json` serves it and installed apps on Macs find the update
  within six hours (or at once with Help > Check for Updates).
- Then publish. Afterwards, the shared checklist's "After publishing" steps (the website,
  live download links, the announcement), and the README's platform table where a status
  changed.

## Secrets

The suite uses the same secret names in every repository (Method Budget's set), so one
1Password item feeds them all. They live in the team 1Password vault and in this
repository's `release` environment, which only `main` and `v*` tags may use, nowhere else. The maintainer sets them from a terminal signed
in to GitHub; each command asks for the value or reads it from standard input:

```bash
gh secret set DEVELOPER_ID_CERT_P12_BASE64 --env release -R method-production-suite/method-storyteller
gh secret set CERT_PASSWORD --env release -R method-production-suite/method-storyteller
gh secret set KEYCHAIN_PASSWORD --env release -R method-production-suite/method-storyteller
gh secret set AC_API_KEY_ID --env release -R method-production-suite/method-storyteller
gh secret set AC_API_ISSUER_ID --env release -R method-production-suite/method-storyteller
gh secret set AC_API_KEY_P8_BASE64 --env release -R method-production-suite/method-storyteller
gh secret set TAURI_SIGNING_PRIVATE_KEY --env release -R method-production-suite/method-storyteller
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release -R method-production-suite/method-storyteller
```

| Secret | Value | Used by |
|---|---|---|
| `DEVELOPER_ID_CERT_P12_BASE64` | the Developer ID Application certificate with its private key, exported as a `.p12`, base64-encoded | `sign-mac` |
| `CERT_PASSWORD` | the password the `.p12` was exported with | `sign-mac` |
| `KEYCHAIN_PASSWORD` | any long random string (it only locks the throwaway keychain on the build machine) | `sign-mac` |
| `AC_API_KEY_ID` | the App Store Connect API key's ID | `sign-mac` |
| `AC_API_ISSUER_ID` | that key's Issuer ID | `sign-mac` |
| `AC_API_KEY_P8_BASE64` | the key's `.p8` file, base64-encoded | `sign-mac` |
| `TAURI_SIGNING_PRIVATE_KEY` | the minisign update key, as the base64 of its secret key box ("Method Storyteller - Update signing key" in 1Password; key ID C4D0E2230F7A95FB) | `sign-update` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | that key's password | `sign-update` |

All eight are required: a job without one of its own stops, and nothing is drafted. The Mac
build is signed with the one Developer ID Application identity the `.p12` holds; its name is
never written in the repository. The Windows app and installer are not signed.

Updates: the update key's names are the suite's (Method Budget's), though Storyteller does not
use Tauri. The public half is `PUBKEY` in `crates/app/src/updates.rs`, and the release stops if the
key is not its other half. A new key means a new `PUBKEY` in a release first, or installed apps
refuse the next update. A rehearsal uses the real key and checks what it signs, so it also
proves the key still works.

## The release workflow

| Job | Keys and permissions | What it does |
|---|---|---|
| `check` | none | the crate ages; then `cargo xtask release-check` (xtask/src/release.rs): the tag is `v` plus the version in `Cargo.toml`, points at this commit, on `main`, and `docs/releases/<version>.md` is written; on `main`, a rehearsal |
| `compile-mac`, `compile-windows`, `compile-linux` | none | compile and package each platform: the Mac app ad-hoc signed, the others finished |
| `sign-mac` | the Apple secrets | `scripts/release/sign-mac.sh`: checks the app against `values.json`, then signs, notarizes and staples it, and makes the disk image and the updater archive |
| `sign-update` | the update key | `scripts/release/sign-update.sh`: signs the updater archive, writes `latest.json` (the one universal archive under `darwin-aarch64` and `darwin-x86_64`) and `SHA256SUMS`, and signs that |
| `verify` | none | `cargo xtask release-verify`: checks the signatures and checksums, installs the update with the app's own updater, asks Gatekeeper, and starts both slices |
| `draft` | contents: write (the only job with it) | runs `gh release create --draft` with the notes and `sign-update`'s files; only on a tag |

Every job builds the commit the run started on. Each gets a machine of its own, and the two that
hold keys compile nothing and run nothing another job made. They download each file by artifact
ID into a folder of its own under `RUNNER_TEMP`, and the scripts check its SHA-256 against the one
its job gave. xtask's `release_workflow` test holds the workflow to all of this.

To try the signing scripts on a Mac, with no keys: `cargo xtask bundle-macos --target
universal-apple-darwin`, pack the app as the workflow's `compile-mac` does, and run
`scripts/release/sign-mac.sh --rehearse` on it. It signs ad hoc and asks nothing of Apple.

Only first-party actions are used, each pinned to the suite's full commit SHA. The two AppImage tools (appimagetool and its
runtime) are downloaded from the AppImage project's GitHub releases and checked against
SHA-256 sums pinned in the workflow; to move to newer ones, update the URLs and the sums
together.
