//! The release workflow keeps its keys apart from everything that compiles: a job that holds a
//! key runs only scripts/release, on files whose origin is fixed, and the one job that can write
//! to the repository holds no key. The tables are this app's; the rules are the suite's.
//!
//! A unit test, not one in `tests/`: an integration test makes `cargo test` rebuild the xtask
//! binary, which Windows can't replace while `cargo xtask ci` is running it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

// This app's tables.

/// Everything before the jobs.
const TOP: &str = r#"name: release
on:
  push:
    tags:
      - "v*"
  workflow_dispatch:
permissions:
  contents: read
concurrency:
  group: release-${{ github.ref }}
  cancel-in-progress: false
jobs:"#;

/// Every job, and the `needs` (and the draft's `if`) that keep the checks from being skipped.
const JOBS: [(&str, &[&str]); 8] = [
    ("check", &[]),
    ("compile-mac", &["needs: check"]),
    ("compile-windows", &["needs: check"]),
    ("compile-linux", &["needs: check"]),
    ("sign-mac", &["needs: [check, compile-mac]"]),
    ("sign-update", &["needs: [check, compile-windows, compile-linux, sign-mac]"]),
    ("verify", &["needs: [check, sign-update]"]),
    ("draft", &["needs: [check, sign-update, verify]", "if: startsWith(github.ref, 'refs/tags/v')"]),
];

/// A job that holds a key, and all that is in it.
struct Signing {
    job: &'static str,
    runs_on: &'static str,
    /// (folder under RUNNER_TEMP, the job whose artifact goes there)
    downloads: &'static [(&'static str, &'static str)],
    /// A command before the key is there.
    prepare: Option<&'static str>,
    secrets: &'static [&'static str],
    /// (variable, the job whose SHA-256 it holds)
    sums: &'static [(&'static str, &'static str)],
    command: &'static str,
    /// (artifact, the one file in it, under RUNNER_TEMP)
    upload: (&'static str, &'static str),
}

const SIGNING: [Signing; 2] = [
    Signing {
        job: "sign-mac",
        runs_on: "macos-15",
        downloads: &[("compiled-mac", "compile-mac")],
        prepare: None,
        secrets: &["DEVELOPER_ID_CERT_P12_BASE64", "CERT_PASSWORD", "KEYCHAIN_PASSWORD", "AC_API_KEY_ID", "AC_API_ISSUER_ID", "AC_API_KEY_P8_BASE64"],
        sums: &[("SHA256", "compile-mac")],
        command: r#"bash scripts/release/sign-mac.sh --tar "$RUNNER_TEMP/compiled-mac/app.tar" --sha256 "$SHA256" --out "$RUNNER_TEMP/signed""#,
        upload: ("signed-mac", "signed/mac.tar"),
    },
    Signing {
        job: "sign-update",
        runs_on: "ubuntu-24.04",
        downloads: &[("signed-mac", "sign-mac"), ("compiled-windows", "compile-windows"), ("compiled-linux", "compile-linux")],
        prepare: Some(r#"bash scripts/release/install-minisign.sh "$RUNNER_TEMP/minisign""#),
        secrets: &["TAURI_SIGNING_PRIVATE_KEY", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"],
        sums: &[("MAC_SHA256", "sign-mac"), ("WINDOWS_SHA256", "compile-windows"), ("LINUX_SHA256", "compile-linux")],
        command: r#"bash scripts/release/sign-update.sh --minisign "$RUNNER_TEMP/minisign/minisign" --out "$RUNNER_TEMP/release" --tar "$RUNNER_TEMP/signed-mac/mac.tar" --sha256 "$MAC_SHA256" --tar "$RUNNER_TEMP/compiled-windows/windows.tar" --sha256 "$WINDOWS_SHA256" --tar "$RUNNER_TEMP/compiled-linux/linux.tar" --sha256 "$LINUX_SHA256""#,
        upload: ("release-files", "release/release.tar"),
    },
];

/// All that the check, verify and draft jobs run.
const COMMANDS: [(&str, &[&str]); 3] = [
    (
        "check",
        &[
            "set -euo pipefail",
            r#"version="$(python3 -I scripts/release/expected.py version)""#,
            r#"python3 -I scripts/check-crate-ages.py --release --tag "v$version""#,
            r#"cargo xtask release-check --ref "$REF" --sha "$GITHUB_SHA""#,
        ],
    ),
    (
        "verify",
        &[
            "set -euo pipefail",
            r#"python3 -I scripts/release/expected.py release --tar "$RUNNER_TEMP/release-files/release.tar" --sha256 "$SHA256" --out "$RUNNER_TEMP/dist""#,
            r#"cargo xtask release-verify --dir "$RUNNER_TEMP/dist""#,
        ],
    ),
    (
        "draft",
        &[
            "set -euo pipefail",
            r#"version="$(python3 -I scripts/release/expected.py version)""#,
            r#"tag="v$version""#,
            r#"dist="$RUNNER_TEMP/dist""#,
            r#"python3 -I scripts/release/expected.py release --tar "$RUNNER_TEMP/release-files/release.tar" --sha256 "$SHA256" --out "$dist""#,
            r#"notes="docs/releases/$version.md""#,
            "prerelease=()",
            r#"case "$version" in *-*) prerelease=(--prerelease) ;; esac"#,
            r#"ls -l "$dist""#,
            r#"if draft="$(gh release view "$tag" --repo "$GITHUB_REPOSITORY" --json isDraft --jq .isDraft 2>/dev/null)"; then"#,
            r#"if [ "$draft" != true ]; then"#,
            r#"echo "::error::$tag is already published; cut the next version instead.""#,
            "exit 1",
            "fi",
            r#"gh release upload "$tag" "$dist"/* --repo "$GITHUB_REPOSITORY" --clobber"#,
            r#"gh release edit "$tag" --repo "$GITHUB_REPOSITORY" --notes-file "$notes""#,
            "else",
            r#"gh release create "$tag" "$dist"/* --repo "$GITHUB_REPOSITORY" --draft --verify-tag \"#,
            r#""${prerelease[@]}" --title "Method Storyteller $version" --notes-file "$notes""#,
            "fi",
        ],
    ),
];

/// Variables a job that doesn't compile may set, besides its secrets and SHA-256s.
const VARIABLES: [&str; 4] = ["REF", "SHA256", "GH_TOKEN", "CARGO_TARGET_DIR"];

// The suite's rules.

const CHECKOUT: &str = "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1";
const DOWNLOAD: &str = "      - uses: actions/download-artifact@3e5f45b2cfb9172054b4087a40e8e0b5a5461e7c # v8.0.1";
const UPLOAD: &str = "      - uses: actions/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a # v7.0.1";

/// A job: its name, the lines before its steps, and its steps' lines. No comments.
struct Job {
    name: String,
    head: Vec<String>,
    steps: Vec<Vec<String>>,
}

impl Job {
    fn text(&self) -> String {
        self.head.iter().chain(self.steps.iter().flatten()).map(|l| format!("{l}\n")).collect()
    }
}

fn workflows() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows")
}

fn release() -> String {
    std::fs::read_to_string(workflows().join("release.yml")).expect("release.yml")
}

/// The lines before `jobs:`, and the jobs, by the YAML's indentation (jobs at two spaces, steps
/// at six).
fn read(workflow: &str) -> (Vec<String>, Vec<Job>) {
    let mut top = Vec::new();
    let mut jobs: Vec<Job> = Vec::new();
    let mut in_jobs = false;
    for line in workflow.lines().filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty()) {
        if !in_jobs {
            in_jobs = line == "jobs:";
            top.push(line.to_string());
        } else if let Some(name) = line.strip_prefix("  ").filter(|l| !l.starts_with(' ')) {
            let name = name.strip_suffix(':').unwrap_or_else(|| panic!("not a job: {line}"));
            jobs.push(Job { name: name.to_string(), head: Vec::new(), steps: Vec::new() });
        } else {
            let job = jobs.last_mut().unwrap_or_else(|| panic!("no job for: {line}"));
            assert!(line.starts_with("    "), "neither a job nor in one: {line}");
            if line.starts_with("      - ") && job.head.last().is_some_and(|l| l == "    steps:") {
                job.steps.push(vec![line.to_string()]);
            } else if let Some(step) = job.steps.last_mut() {
                assert!(line.starts_with("        "), "not in a step: {line}");
                step.push(line.to_string());
            } else {
                job.head.push(line.to_string());
            }
        }
    }
    (top, jobs)
}

/// A step or a job's head from its lines, each with its indentation.
fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

/// The one way to download: by ID, into a folder of its own under RUNNER_TEMP.
/// merge-multiple: the files go there whatever the artifact is called.
fn download(folder: &str, from: &str) -> Vec<String> {
    lines(&format!(
        "{DOWNLOAD}\n        with:\n          artifact-ids: ${{{{ needs.{from}.outputs.id }}}}\n          path: ${{{{ runner.temp }}}}/{folder}\n          merge-multiple: true"
    ))
}

fn sum(variable: &str, from: &str) -> String {
    format!("          {variable}: ${{{{ needs.{from}.outputs.sha256 }}}}")
}

fn outputs(step: &str) -> Vec<String> {
    lines(&format!("    outputs:\n      id: ${{{{ steps.upload.outputs.artifact-id }}}}\n      sha256: ${{{{ steps.{step}.outputs.sha256 }}}}"))
}

/// What a job's own steps run, line by line.
fn commands(job: &Job) -> Vec<&str> {
    let mut found = Vec::new();
    for step in &job.steps {
        if let Some(at) = step.iter().position(|l| l.starts_with("        run:")) {
            let one = step[at]["        run:".len()..].trim().trim_start_matches('|');
            found.extend(Some(one).filter(|l| !l.is_empty()));
            found.extend(step[at + 1..].iter().map(|l| l.trim()));
        }
    }
    found
}

/// Everything wrong with a job that holds a key.
fn signing_problems(job: &Job, want: &Signing) -> Vec<&'static str> {
    let mut found = Vec::new();
    let with = |action: &str| job.steps.iter().filter(|s| s[0] == action).cloned().collect::<Vec<_>>();
    let downloads: Vec<_> = want.downloads.iter().map(|(folder, from)| download(folder, from)).collect();
    if with(DOWNLOAD) != downloads {
        found.push("downloads");
    }
    let (name, file) = want.upload;
    let upload = format!(
        "{UPLOAD}\n        id: upload\n        with:\n          name: {name}\n          path: ${{{{ runner.temp }}}}/{file}\n          if-no-files-found: error\n          retention-days: 1"
    );
    if with(UPLOAD) != [lines(&upload)] {
        found.push("uploads");
    }
    // The named commands and no others, and the secrets in the last one's step only. Values go
    // through env, never into the command's text.
    let mut sign = lines("        id: sign\n        env:");
    sign.extend(want.secrets.iter().map(|s| format!("          {s}: ${{{{ secrets.{s} }}}}")));
    sign.extend(want.sums.iter().map(|(variable, from)| sum(variable, from)));
    sign.extend(lines(&format!("        run: |\n          {}", want.command)));
    let mut runs: Vec<_> = want.prepare.iter().map(|c| lines(&format!("        run: |\n          {c}"))).collect();
    runs.push(sign);
    let own: Vec<_> = job.steps.iter().filter(|s| ![CHECKOUT, DOWNLOAD, UPLOAD].contains(&s[0].as_str())).collect();
    if !own.iter().all(|s| s[0].starts_with("      - name: ")) || !own.iter().map(|s| &s[1..]).eq(runs.iter().map(|r| &r[..])) {
        found.push("commands");
    }
    let mut head = lines(&format!("    environment: release\n    runs-on: {}\n    permissions:\n      contents: read", want.runs_on));
    head.extend(outputs("sign"));
    head.push("    steps:".into());
    let free = ["    name: ", "    needs: ", "    timeout-minutes: "];
    if !job.head.iter().filter(|l| !free.iter().any(|f| l.starts_with(f))).eq(&head) {
        found.push("settings");
    }
    found
}

/// Everything wrong with the workflow.
fn problems(workflow: &str) -> Vec<String> {
    let (top, jobs) = read(workflow);
    let mut found = Vec::new();
    if top != lines(TOP) {
        found.push("workflow: settings".to_string());
    }
    if !jobs.iter().map(|j| j.name.as_str()).eq(JOBS.map(|(name, _)| name)) {
        found.push("workflow: jobs".into());
    }
    // No secret, environment or write permission but the tables'.
    let all: Vec<String> = jobs.iter().flat_map(|j| j.text().lines().map(str::to_string).collect::<Vec<_>>()).collect();
    let count = |word: &str| all.iter().filter(|l| l.contains(word)).count();
    if count("secrets") != SIGNING.iter().map(|s| s.secrets.len()).sum::<usize>() || count("environment") != SIGNING.len() {
        found.push("workflow: secrets".into());
    }
    let writer = jobs.iter().find(|j| j.name == "draft").is_some_and(|j| j.head.iter().any(|l| l.starts_with("      contents: write")));
    if !writer || count("write") != 1 {
        found.push("workflow: permissions".into());
    }
    for (job, (_, needs)) in jobs.iter().zip(JOBS) {
        let mut bad = |what: &str| found.push(format!("{}: {what}", job.name));
        // Every job builds the run's commit, and nothing is skipped or fails unseen.
        let checkout = lines(&format!("{CHECKOUT}\n        with:\n          ref: ${{{{ github.sha }}}}\n          persist-credentials: false"));
        let checkouts = job.steps.iter().filter(|s| s[0].contains("checkout")).count();
        if checkouts != 1 || !job.steps[0].starts_with(&checkout) || job.steps[0][4..].iter().any(|l| l != "          fetch-depth: 0") {
            bad("checkout");
        }
        let gates = job.head.iter().map(|l| l.trim()).filter(|l| l.starts_with("needs:") || l.starts_with("if:"));
        if !gates.eq(needs.iter().copied()) || job.text().contains("continue-on-error") {
            bad("checks");
        }
        if job.steps.iter().any(|s| s[0].contains("uses:") && ![CHECKOUT, DOWNLOAD, UPLOAD].contains(&s[0].as_str())) {
            bad("actions");
        }
        if commands(job).iter().any(|l| l.contains("${{")) {
            bad("commands");
        }
        let uses_needs = job.text().lines().filter(|l| l.contains("needs.")).count();
        if let Some(signing) = SIGNING.iter().find(|s| s.job == job.name) {
            signing_problems(job, signing).into_iter().for_each(&mut bad);
        } else if job.name.starts_with("compile-") {
            if uses_needs != 0 || !job.head.windows(3).any(|w| w == outputs("pack")) {
                bad("outputs");
            }
        } else {
            // check, verify and draft: plain steps, the listed commands, and sign-update's files.
            let keys = ["id", "env", "run", "with"];
            let key =
                |l: &str| l.strip_prefix("        ").filter(|l| !l.starts_with(' ')).map(|l| l.split(':').next().unwrap_or_default().to_string());
            let plain = |s: &Vec<String>| {
                (s[0].contains("uses:") || s[0].starts_with("      - name: ")) && s.iter().filter_map(|l| key(l)).all(|k| keys.contains(&k.as_str()))
            };
            let variable = |l: &&String| {
                l.split_once(": ").is_some_and(|(k, _)| {
                    k.starts_with("      ") && k.trim().bytes().all(|b| b.is_ascii_uppercase() || b == b'_' || b.is_ascii_digit())
                })
            };
            let text = lines(&job.text());
            if !job.steps.iter().all(plain)
                || text.iter().filter(variable).any(|l| !VARIABLES.contains(&l.trim().split(':').next().unwrap_or_default()))
            {
                bad("steps");
            }
            if let Some((_, want)) = COMMANDS.iter().find(|(name, _)| *name == job.name)
                && commands(job) != *want
            {
                bad("commands");
            }
            let downloads: Vec<_> = job.steps.iter().filter(|s| s[0] == DOWNLOAD).collect();
            if job.name == "check" {
                if uses_needs != 0 || !downloads.is_empty() {
                    bad("downloads");
                }
            } else if downloads != [&download("release-files", "sign-update")] || !text.contains(&sum("SHA256", "sign-update")) || uses_needs != 2 {
                bad("downloads");
            }
        }
    }
    found
}

#[test]
fn the_release_keeps_its_keys_apart() {
    assert_eq!(problems(&release()), Vec::<String>::new());
}

/// One careless edit for each rule, refused by that rule.
#[test]
fn a_careless_edit_is_refused() {
    let good = release();
    for (why, from, to) in [
        // A signing job runs only its scripts, and a secret is only in its own job's signing step.
        ("sign-update: commands", "      - name: minisign\n", "      - run: make\n      - name: minisign\n"),
        ("workflow: secrets", "      SHA256: ${{ needs.sign-update", "      K: ${{ secrets.K }}\n          SHA256: ${{ needs.sign-update"),
        // Each ID, SHA-256 and output comes from its own job, into its own folder.
        ("sign-update: downloads", "needs.sign-mac.outputs.id", "needs.compile-linux.outputs.id"),
        ("sign-update: commands", "needs.sign-mac.outputs.sha256", "needs.compile-linux.outputs.sha256"),
        ("sign-mac: settings", "steps.sign.outputs.sha256", "needs.compile-mac.outputs.sha256"),
        ("compile-mac: outputs", "steps.pack.outputs.sha256", "steps.other.outputs.sha256"),
        ("sign-mac: downloads", "${{ runner.temp }}/compiled-mac", "${{ runner.temp }}"),
        ("draft: downloads", "${{ runner.temp }}/release-files", "."),
        // Uploads take one file and no key.
        ("sign-mac: uploads", "${{ runner.temp }}/signed/mac.tar\n", "${{ runner.temp }}\n"),
        ("sign-mac: uploads", "signed/mac.tar\n", "signed/mac.tar\n        env:\n          K: ${{ secrets.K }}\n"),
        ("sign-mac: uploads", "signed/mac.tar\n", "signed/mac.tar\n        env:\n          NODE_OPTIONS: x\n"),
        // Triggers, settings, permissions and the signing environment.
        ("workflow: settings", "\non:\n", "\non:\n  pull_request_target:\n"),
        ("workflow: permissions", "    permissions:\n      contents: read\n", "    permissions: write-all\n"),
        ("sign-mac: settings", "    environment: release\n", "    environment: release\n    container: x\n"),
        // Nothing skips the checks, and a release is only ever drafted.
        ("verify: commands", "cargo xtask release-verify --dir \"$RUNNER_TEMP/dist\"\n", "true\n"),
        ("check: commands", "check-crate-ages.py --release --tag", "check-crate-ages.py --tag"),
        ("check: commands", "run: cargo xtask release-check", "run: true || cargo xtask release-check"),
        ("verify: steps", "      - name: Check the release\n", "      - name: Check the release\n        if: false\n"),
        ("draft: checks", "    needs: [check, sign-update, verify]\n", "    needs: [check, sign-update]\n"),
        ("draft: checks", "startsWith(github.ref, 'refs/tags/v')", "always()"),
        ("draft: commands", "--draft --verify-tag", "--verify-tag"),
        ("draft: commands", "          ls -l \"$dist\"\n", "          sh \"$dist/x\"\n          ls -l \"$dist\"\n"),
        ("draft: commands", "      - name: Draft the release\n", "      - name: x\n        run:\n          sh x\n      - name: Draft the release\n"),
        ("check: checkout", "ref: ${{ github.sha }}", "ref: main"),
    ] {
        assert!(good.contains(from), "not in release.yml: {from}");
        let found = problems(&good.replace(from, to));
        assert!(found.iter().any(|p| p == why), "{from:?} -> {to:?}: wanted {why:?}, found {found:?}");
    }
}

/// What is wrong with any other workflow: it can reach a key, or write more than an issue.
fn other_problems(workflow: &str) -> Vec<&str> {
    let words = ["secrets", "environment:", "pull_request_target", "workflow_run", ": write"];
    let code = workflow.lines().map(str::trim).filter(|l| !l.starts_with('#') && *l != "issues: write");
    code.filter(|l| words.iter().any(|w| l.contains(w))).collect()
}

#[test]
fn no_other_workflow_reaches_a_key_or_writes() {
    for entry in std::fs::read_dir(workflows()).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\npermissions:\n  contents: read\n"), "{}", path.display());
        if !path.ends_with("release.yml") {
            assert_eq!(other_problems(&text), Vec::<&str>::new(), "{}", path.display());
        }
    }
    assert!(!other_problems(&release()).is_empty());
}

/// ci.yml compares every script the signing jobs run with method-libs' own.
#[test]
fn every_release_script_is_the_suites() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/release");
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    assert_eq!(files, ["expected.py", "install-minisign.sh", "latest.py", "sign-mac.sh", "sign-update.sh", "values.json"]);
    let ci = std::fs::read_to_string(workflows().join("ci.yml")).unwrap();
    assert!(ci.contains("          for script in scripts/check-crate-ages.py scripts/release/{expected.py,latest.py,sign-mac.sh,sign-update.sh,install-minisign.sh}; do\n"));
    assert!(ci.contains("$METHOD_LIBS/$script\" | cmp - \"$script\"\n"));
}
