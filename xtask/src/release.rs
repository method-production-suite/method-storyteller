//! The release workflow's own logic, here rather than as shell inside the YAML, so it runs and
//! is tested on any machine (the tech-debt audit, 2026-11-17):
//!
//! - `cargo xtask release-check`: whether the run may go ahead. Run by hand on main, it is a
//!   rehearsal of main's latest commit; a tag must be `vX.Y.Z` or `vX.Y.Z-pre`, match the version
//!   in Cargo.toml and point at the run's commit, on main. Either way the version's notes must be
//!   written.
//! - `cargo xtask release-verify`: a finished release does what it should. Its checksums and
//!   signatures check against the app's public key; the app's own updater accepts the update and
//!   installs it over the app from the disk image, which must be by the same team; Gatekeeper
//!   accepts both; and both slices of the app start. On a Mac. `--rehearsal-key <base64>` checks a
//!   local rehearsal instead: another public key, and nothing asked of Apple.
//!
//! Neither meets a secret, and no job takes anything from them but a pass or a fail.

use std::path::Path;
use std::process::Command;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use method_update::{Installer, Release, TargetSet, verify};
use sha2::{Digest, Sha256};

use crate::package::{APP_BIN, APP_NAME, DMG};

const REPO: &str = "method-production-suite/method-storyteller";

/// `vX.Y.Z` or `vX.Y.Z-pre`, where the pre-release part is letters, digits and dots.
fn is_version_tag(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix('v') else { return false };
    let (core, pre) = match rest.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (rest, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    numbers.len() == 3
        && numbers.iter().all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        && pre.is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.'))
}

/// What is wrong with a version's notes, if anything: missing, empty, or still holding the
/// skeleton's `{{placeholders}}`.
fn notes_problem(path: &str, text: Option<&str>) -> Option<String> {
    match text {
        None => Some(format!("{path} is missing: write it from docs/release-notes-template.md first.")),
        Some(t) if t.trim().is_empty() => Some(format!("{path} is empty: write it from docs/release-notes-template.md first.")),
        Some(t) if t.contains("{{") => Some(format!("{path} still has {{{{placeholders}}}} from the skeleton.")),
        Some(_) => None,
    }
}

/// The version in `root`'s Cargo.toml, as it is checked out now.
fn version_at(root: &Path) -> Result<String, String> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    crate::package::version_from_manifest(&manifest).ok_or_else(|| "no version under [workspace.package] in Cargo.toml".into())
}

fn check_notes(root: &Path, version: &str) -> Result<(), String> {
    let path = format!("docs/releases/{version}.md");
    let text = std::fs::read_to_string(root.join(&path)).ok();
    notes_problem(&path, text.as_deref()).map_or(Ok(()), Err)
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git").args(args).current_dir(root).output().map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn arg<'a>(values: &'a [(String, String)], name: &str) -> &'a str {
    values.iter().find(|(n, _)| n == name).map_or("", |(_, v)| v.as_str())
}

fn flags(rest: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut values = Vec::new();
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        let name = flag.strip_prefix("--").ok_or_else(|| format!("unexpected argument {flag}"))?;
        // An empty value is allowed: a tag push has no input tag.
        let value = it.next().ok_or_else(|| format!("--{name} needs a value"))?;
        values.push((name.to_string(), value.clone()));
    }
    Ok(values)
}

/// `cargo xtask release-check --ref R --sha S`.
pub fn check_command(root: &Path, rest: &[String]) -> Result<(), String> {
    let values = flags(rest)?;
    println!("{}", check(root, arg(&values, "ref"), arg(&values, "sha"))?);
    Ok(())
}

fn check(root: &Path, git_ref: &str, sha: &str) -> Result<String, String> {
    let version = version_at(root)?;
    // A rehearsal: run by hand on main. It builds, signs and checks main's latest commit exactly
    // as a release would, with its notes, and drafts nothing.
    if git_ref == "refs/heads/main" {
        check_notes(root, &version)?;
        return Ok(format!("Rehearsing v{version} on main ({sha})."));
    }
    let Some(tag) = git_ref.strip_prefix("refs/tags/") else {
        return Err(format!("{git_ref} is neither main nor a tag."));
    };
    if !is_version_tag(tag) {
        return Err(format!("{tag} is not a version tag (vX.Y.Z or vX.Y.Z-pre)."));
    }
    // Every job builds the run's commit, so the tag must still be at it. Names are given in
    // full, so each means one thing.
    let commit = git(root, &["rev-parse", "--verify", &format!("refs/tags/{tag}^{{commit}}")]).map_err(|_| format!("there is no tag {tag}."))?;
    if commit != sha || git(root, &["rev-parse", "HEAD"])? != sha {
        return Err(format!("{tag} points at {commit}, not {sha}, the commit being built."));
    }
    // A tag on a side branch must not build a release.
    if git(root, &["merge-base", "--is-ancestor", &commit, "refs/remotes/origin/main"]).is_err() {
        return Err(format!("{tag} points at a commit that is not on main."));
    }
    if tag != format!("v{version}") {
        return Err(format!("the tag {tag} is not v{version}, the version in Cargo.toml."));
    }
    check_notes(root, &version)?;
    Ok(format!("Building {tag} ({sha})."))
}

/// `SHA256SUMS` for every file in `dir` but itself and its signature, in `sha256sum`'s format and name order.
fn checksums(dir: &Path) -> Result<String, String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "SHA256SUMS" && name != "SHA256SUMS.minisig")
        .collect();
    names.sort();
    let mut out = String::new();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        let digest = Sha256::digest(&bytes);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        out.push_str(&format!("{hex}  {name}\n"));
    }
    Ok(out)
}

pub fn archive_name(version: &str) -> String {
    format!("Method-Storyteller_{version}_universal.app.tar.gz")
}

/// The `PUBKEY` constant in crates/app/src/updates.rs.
fn app_public_key(root: &Path) -> Result<String, String> {
    let source = std::fs::read_to_string(root.join("crates/app/src/updates.rs")).map_err(|e| e.to_string())?;
    let line = source.lines().find(|l| l.trim_start().starts_with("const PUBKEY: &str = \"")).ok_or("no PUBKEY in updates.rs")?;
    let key = line.split('"').nth(1).unwrap_or_default();
    if key.is_empty() {
        return Err("PUBKEY in updates.rs is empty: the app would refuse any update".into());
    }
    Ok(key.to_string())
}

/// The release's files as installed apps and Method Launcher check them, on any machine.
/// Returns the update archive, which can now be believed.
fn check_files(dir: &Path, version: &str, pubkey: &str) -> Result<Vec<u8>, String> {
    let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let text = |name: &str| read(name).and_then(|b| String::from_utf8(b).map_err(|e| format!("{name}: {e}")));

    let sums = text("SHA256SUMS")?;
    if checksums(dir)? != sums {
        return Err("SHA256SUMS does not match the files.".into());
    }
    let signature = STANDARD.encode(read("SHA256SUMS.minisig")?);
    verify::verify_signature(sums.as_bytes(), &signature, pubkey, version, true).map_err(|e| format!("SHA256SUMS.minisig: {e}"))?;

    let release = Release::parse(&text("latest.json")?).map_err(|e| format!("latest.json: {e}"))?;
    if release.version.to_string() != version {
        return Err(format!("latest.json announces {}, not {version}", release.version));
    }
    let archive = read(&archive_name(version))?;
    let want = format!("https://github.com/{REPO}/releases/download/v{version}/{}", archive_name(version));
    // Each kind of Mac is offered the one universal archive.
    for arch in ["aarch64", "x86_64"] {
        let offered = TargetSet::new("darwin", arch, Some(Installer::App)).pick(&release)?.clone();
        if offered.url != want {
            return Err(format!("latest.json points at {}, not {want}", offered.url));
        }
        verify::verify_signature(&archive, &offered.signature, pubkey, version, true).map_err(|e| format!("the update, for {arch}: {e}"))?;
    }
    Ok(archive)
}

/// What a command printed, or an error if it failed.
fn tool(program: &str, args: &[&str]) -> Result<String, String> {
    println!("$ {program} {}", args.join(" "));
    let out = Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `cargo xtask release-verify --dir D [--rehearsal-key K]`.
pub fn verify_command(root: &Path, rest: &[String]) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("release-verify runs on macOS only".into());
    }
    let values = flags(rest)?;
    let dir = arg(&values, "dir");
    if dir.is_empty() {
        return Err("usage: cargo xtask release-verify --dir <folder> [--rehearsal-key <base64>]".into());
    }
    let rehearsal_key = arg(&values, "rehearsal-key");
    let apple = rehearsal_key.is_empty();
    let pubkey = if apple { app_public_key(root)? } else { rehearsal_key.to_string() };
    let work = std::env::temp_dir().join(format!("storyteller-release-verify-{}", std::process::id()));
    std::fs::create_dir(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let result = verify_release(Path::new(dir), &version_at(root)?, &pubkey, apple, &work);
    let _ = std::fs::remove_dir_all(&work);
    result.map(|()| println!("release-verify: ok"))
}

fn verify_release(dir: &Path, version: &str, pubkey: &str, apple: bool, work: &Path) -> Result<(), String> {
    let archive = check_files(dir, version, pubkey)?;
    let shown = |p: &Path| p.display().to_string();

    // The app in the disk image, copied out as a person would.
    let (dmg, mount, app) = (shown(&dir.join(DMG)), work.join("image"), work.join(format!("{APP_NAME}.app")));
    std::fs::create_dir(&mount).map_err(|e| e.to_string())?;
    let mount = shown(&mount);
    tool("codesign", &["--verify", "--strict", &dmg])?;
    if apple {
        tool("xcrun", &["stapler", "validate", &dmg])?;
        tool("spctl", &["--assess", "--type", "open", "--context", "context:primary-signature", &dmg])?;
    }
    tool("hdiutil", &["attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint", &mount, &dmg])?;
    let copied = tool("ditto", &[&format!("{mount}/{APP_NAME}.app"), &shown(&app)]);
    tool("hdiutil", &["detach", "-quiet", &mount])?;
    copied?;
    check_app(&app, version, apple)?;

    // The app's own updater installs the update over it. On a release that includes the check
    // that the new app is signed by the installed one's team.
    let names = method_update::BundleNames::new(format!("{APP_NAME}.app"));
    let no_admin = |_: &Path, _: &Path| Err(method_update::InstallError::NeedsAdmin("an administrator was asked for".into()));
    let installed = method_update::install::install_app(&archive, &app, &names, &no_admin).map_err(|e| format!("installing the update: {e}"))?;
    check_app(&installed.bundle, version, apple)
}

/// The app at `app` is whole, Gatekeeper accepts it, and both of its slices start.
fn check_app(app: &Path, version: &str, apple: bool) -> Result<(), String> {
    let path = app.display().to_string();
    tool("codesign", &["--verify", "--deep", "--strict", &path])?;
    if apple {
        tool("xcrun", &["stapler", "validate", &path])?;
        tool("spctl", &["--assess", "--type", "execute", &path])?;
    }
    let exe = app.join("Contents/MacOS").join(APP_BIN).display().to_string();
    for slice in ["-arm64", "-x86_64"] {
        let said = tool("arch", &[slice, &exe, "--version"])?;
        if !said.split_whitespace().any(|word| word == version) {
            return Err(format!("the app's {slice} slice says it is {said:?}, not {version}"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn version_tags() {
        for good in ["v0.7.0", "v1.20.3", "v0.8.0-beta.1", "v2.0.0-rc1"] {
            assert!(is_version_tag(good), "{good}");
        }
        for bad in ["0.7.0", "v0.7", "v0.7.0.1", "v0.7.x", "v0.7.0-", "v0.7.0-beta_1", "v", "", "v.7.0", "release-0.7.0"] {
            assert!(!is_version_tag(bad), "{bad}");
        }
    }

    #[test]
    fn notes_must_be_written() {
        let path = "docs/releases/0.7.0.md";
        assert!(notes_problem(path, None).unwrap().contains("is missing"));
        assert!(notes_problem(path, Some("  \n")).unwrap().contains("is empty"));
        assert!(notes_problem(path, Some("# Method Storyteller {{version}}")).unwrap().contains("{{placeholders}}"));
        assert_eq!(notes_problem(path, Some("# Method Storyteller 0.7.0\n")), None);
    }

    /// A repository with a commit on main for each version, tagged, and origin/main at the last
    /// commit on main; then a commit on a side branch, tagged v9.9.9.
    fn repository(name: &str) -> std::path::PathBuf {
        let dir = scratch(name);
        let git = |args: &[&str]| {
            let out = Command::new("git").args(args).current_dir(&dir).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "--quiet", "--initial-branch", "main"]);
        let commit = |version: &str, notes: Option<&str>| {
            std::fs::write(dir.join("Cargo.toml"), format!("[workspace]\n\n[workspace.package]\nversion = \"{version}\"\n")).unwrap();
            std::fs::create_dir_all(dir.join("docs/releases")).unwrap();
            if let Some(notes) = notes {
                std::fs::write(dir.join(format!("docs/releases/{version}.md")), notes).unwrap();
            }
            git(&["add", "-A"]);
            git(&["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "--quiet", "-m", version]);
        };
        commit("0.6.0", Some("# Method Storyteller 0.6.0\n"));
        git(&["tag", "v0.6.0"]);
        git(&["tag", "v0.6.5"]);
        commit("0.7.0", None);
        git(&["tag", "v0.7.0"]);
        git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        git(&["switch", "--quiet", "-c", "side"]);
        commit("9.9.9", Some("# Method Storyteller 9.9.9\n"));
        git(&["tag", "v9.9.9"]);
        git(&["switch", "--quiet", "main"]);
        dir
    }

    /// The check, as a run on `tag` makes it: the tag's commit checked out.
    fn on_tag(dir: &Path, tag: &str) -> Result<String, String> {
        let git_ref = format!("refs/tags/{tag}");
        git(dir, &["checkout", "--quiet", "--detach", &git_ref]).unwrap();
        check(dir, &git_ref, &git(dir, &["rev-parse", "HEAD"]).unwrap())
    }

    #[test]
    fn a_tag_builds_only_its_own_version_from_main_with_notes() {
        let dir = repository("tags");
        assert!(on_tag(&dir, "v0.6.0").unwrap().starts_with("Building v0.6.0"));
        assert!(on_tag(&dir, "v0.6.5").unwrap_err().contains("is not v0.6.0"));
        assert!(on_tag(&dir, "v0.7.0").unwrap_err().contains("0.7.0.md is missing"));
        assert!(on_tag(&dir, "v9.9.9").unwrap_err().contains("not on main"));
        assert!(check(&dir, "refs/tags/v0.5.0", "abc").unwrap_err().contains("there is no tag v0.5.0"));
        assert!(check(&dir, "refs/tags/latest", "abc").unwrap_err().contains("not a version tag"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_tag_means_its_own_commit_whatever_else_has_its_name() {
        let dir = repository("names");
        let run = |args: &[&str]| git(&dir, args).unwrap();
        let (tagged, side) = (run(&["rev-parse", "refs/tags/v0.6.0"]), run(&["rev-parse", "refs/heads/side"]));
        // A branch named like the tag, at another commit; and an annotated tag.
        run(&["update-ref", "refs/heads/v0.6.0", &side]);
        run(&["-c", "user.name=Test", "-c", "user.email=test@example.com", "tag", "-f", "-a", "-m", "0.6.0", "v0.6.0", &tagged]);
        on_tag(&dir, "v0.6.0").unwrap();
        assert_eq!(run(&["rev-parse", "HEAD"]), tagged);
        // The tag moved after the run began, or another commit is checked out.
        assert!(check(&dir, "refs/tags/v0.6.0", &side).unwrap_err().contains("not"));
        run(&["checkout", "--quiet", "--detach", &side]);
        assert!(check(&dir, "refs/tags/v0.6.0", &tagged).unwrap_err().contains("the commit being built"));
        // A branch alone is not a tag, and a tag called origin/main is not main.
        run(&["update-ref", "refs/heads/v0.5.0", &tagged]);
        assert!(check(&dir, "refs/tags/v0.5.0", &tagged).unwrap_err().contains("no tag"));
        run(&["update-ref", "refs/tags/origin/main", &side]);
        assert!(on_tag(&dir, "v9.9.9").unwrap_err().contains("not on main"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_rehearsal_runs_on_main_with_notes() {
        let dir = repository("rehearsal");
        assert!(check(&dir, "refs/heads/side", "abc").unwrap_err().contains("neither main nor a tag"));
        // main's latest commit is 0.7.0, which has no notes yet.
        assert!(check(&dir, "refs/heads/main", "abc").unwrap_err().contains("0.7.0.md is missing"));
        std::fs::write(dir.join("docs/releases/0.7.0.md"), "# Method Storyteller 0.7.0\n").unwrap();
        assert!(check(&dir, "refs/heads/main", "abc").unwrap().starts_with("Rehearsing v0.7.0"));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("storyteller-xtask-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn checksums_are_written_as_sha256sum_writes_them() {
        let dir = scratch("sums");
        std::fs::write(dir.join("b.txt"), "abc").unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        std::fs::write(dir.join("SHA256SUMS"), "stale").unwrap();
        std::fs::write(dir.join("SHA256SUMS.minisig"), "stale").unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();
        assert_eq!(
            checksums(&dir).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  a.txt\n\
             ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  b.txt\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    /// An invented release, finished and signed as scripts/release/sign-update.sh does.
    fn write_release(dir: &Path, pair: &minisign::KeyPair, signed_version: &str) {
        let sign = |bytes: &[u8], name: &str| {
            let comment = format!("timestamp:1\tfile:{name}\tversion:{signed_version}");
            minisign::sign(None, &pair.sk, bytes, Some(&comment), None).unwrap().to_string()
        };
        let name = archive_name("0.7.0");
        std::fs::write(dir.join(DMG), "an image").unwrap();
        std::fs::write(dir.join(&name), "an archive").unwrap();
        let sig = STANDARD.encode(sign(b"an archive", &name));
        let offer = serde_json::json!({"signature": sig, "url": format!("https://github.com/{REPO}/releases/download/v0.7.0/{name}")});
        let manifest = serde_json::json!({"version": "0.7.0", "platforms": {"darwin-aarch64": offer, "darwin-x86_64": offer}});
        std::fs::write(dir.join("latest.json"), manifest.to_string()).unwrap();
        let sums = checksums(dir).unwrap();
        std::fs::write(dir.join("SHA256SUMS"), &sums).unwrap();
        std::fs::write(dir.join("SHA256SUMS.minisig"), sign(sums.as_bytes(), "SHA256SUMS")).unwrap();
    }

    #[test]
    fn only_a_release_the_app_would_install_passes() {
        let dir = scratch("release");
        let pair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let key = |pair: &minisign::KeyPair| STANDARD.encode(pair.pk.to_box().unwrap().to_string());
        write_release(&dir, &pair, "0.7.0");
        assert_eq!(check_files(&dir, "0.7.0", &key(&pair)).unwrap(), b"an archive");

        let stranger = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        assert!(check_files(&dir, "0.7.0", &key(&stranger)).unwrap_err().contains("SHA256SUMS.minisig"));
        assert!(check_files(&dir, "0.7.1", &key(&pair)).is_err());
        std::fs::write(dir.join(DMG), "another image").unwrap();
        assert!(check_files(&dir, "0.7.0", &key(&pair)).unwrap_err().contains("does not match"));
        write_release(&dir, &pair, "0.6.0");
        assert!(check_files(&dir, "0.7.0", &key(&pair)).unwrap_err().contains("0.6.0"));
        write_release(&dir, &pair, "0.7.0");
        std::fs::remove_file(dir.join("SHA256SUMS.minisig")).unwrap();
        assert!(check_files(&dir, "0.7.0", &key(&pair)).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_app_carries_a_public_key() {
        assert!(method_update::verify::decode_public_key(&app_public_key(root()).unwrap()).is_ok());
    }

    /// scripts/release/values.json says what the packaging code makes.
    #[test]
    fn the_release_scripts_expect_what_is_packaged() {
        use crate::package::{APPIMAGE, DEB, DOCUMENT_KINDS, SETUP_EXE};
        let text = std::fs::read_to_string(root().join("scripts/release/values.json")).unwrap();
        let values: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(values["repo"], REPO);
        assert_eq!(values["app"], format!("{APP_NAME}.app"));
        assert_eq!(values["executable"], APP_BIN);
        assert_eq!(values["dmg"], DMG);
        assert_eq!(values["archs"], serde_json::json!(["arm64", "x86_64"]));
        assert_eq!(values["public_key_file"], "crates/app/src/updates.rs");
        assert_eq!(values["archive"], archive_name("{version}"));
        assert_eq!(values["other_files"], serde_json::json!([SETUP_EXE, DEB, APPIMAGE]));
        let mut files = vec!["Contents/Info.plist".to_string(), "Contents/PkgInfo".into(), format!("Contents/MacOS/{APP_BIN}")];
        files.push("Contents/Resources/AppIcon.icns".into());
        files.extend(DOCUMENT_KINDS.map(|kind| format!("Contents/Resources/document-{kind}.icns")));
        assert_eq!(values["files"], serde_json::json!(files));
        let plist = std::fs::read_to_string(root().join("packaging/macos/Info.plist")).unwrap();
        assert!(plist.contains(&format!("<string>{}</string>", values["bundle_id"].as_str().unwrap())));
    }
}
