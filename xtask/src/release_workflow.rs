//! The release workflow keeps its keys apart from everything that compiles: a job that holds a
//! key runs only scripts/release, on files it takes by artifact ID into folders of their own,
//! and the one job that can write to the repository holds no key. Read from the YAML as text,
//! strictly: what these tests don't recognise in such a job, they refuse.
//!
//! A unit test, not one in `tests/`: an integration test makes `cargo test` rebuild the xtask
//! binary, which Windows can't replace while `cargo xtask ci` is running it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

const CHECKOUT: &str = "      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1";
const DOWNLOAD: &str = "      - uses: actions/download-artifact@3e5f45b2cfb9172054b4087a40e8e0b5a5461e7c # v8.0.1";
const UPLOAD: &str = "      - uses: actions/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a # v7.0.1";

const APPLE: [&str; 6] =
    ["DEVELOPER_ID_CERT_P12_BASE64", "CERT_PASSWORD", "KEYCHAIN_PASSWORD", "AC_API_KEY_ID", "AC_API_ISSUER_ID", "AC_API_KEY_P8_BASE64"];
const UPDATE: [&str; 2] = ["TAURI_SIGNING_PRIVATE_KEY", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"];

/// The jobs that hold keys, with the secrets each may read and everything each may run.
fn signing_jobs() -> [(&'static str, Vec<&'static str>, Vec<&'static str>); 2] {
    [
        (
            "sign-mac",
            APPLE.to_vec(),
            vec![r#"bash scripts/release/sign-mac.sh --tar "$RUNNER_TEMP/compiled-mac/app.tar" --sha256 "$SHA256" --out "$RUNNER_TEMP/signed""#],
        ),
        (
            "sign-update",
            UPDATE.to_vec(),
            vec![
                r#"bash scripts/release/install-minisign.sh "$RUNNER_TEMP/minisign""#,
                r#"bash scripts/release/sign-update.sh --minisign "$RUNNER_TEMP/minisign/minisign" --out "$RUNNER_TEMP/release" --tar "$RUNNER_TEMP/signed-mac/mac.tar" --sha256 "$MAC_SHA256" --tar "$RUNNER_TEMP/compiled-windows/windows.tar" --sha256 "$WINDOWS_SHA256" --tar "$RUNNER_TEMP/compiled-linux/linux.tar" --sha256 "$LINUX_SHA256""#,
            ],
        ),
    ]
}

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

/// Everything wrong with a workflow.
fn problems(workflow: &str) -> Vec<String> {
    let (top, jobs) = read(workflow);
    let mut found = Vec::new();
    let mut wrong = |job: &str, what: &str| found.push(format!("{job}: {what}"));
    let signing = signing_jobs();

    if !top.join("\n").contains("\npermissions:\n  contents: read\n") {
        wrong("workflow", "permissions are not contents: read");
    }
    if top.iter().any(|l| l.contains("secrets") || l.starts_with("env:") || l.starts_with("defaults:") || l.contains("inputs:")) {
        wrong("workflow", "secrets, env, defaults or inputs for every job");
    }
    for (name, _, _) in &signing {
        if jobs.iter().filter(|j| j.name == *name).count() != 1 {
            wrong(name, "missing");
        }
    }
    for job in &jobs {
        let text = job.text();
        let mut bad = |what: &str| wrong(&job.name, what);
        for step in job.steps.iter().filter(|s| s[0].contains("actions/checkout@")) {
            let want = [CHECKOUT, "        with:", "          ref: ${{ github.sha }}", "          persist-credentials: false"];
            if !step.iter().take(4).eq(want) || step.iter().skip(4).any(|l| l != "          fetch-depth: 0") {
                bad("checks out something else");
            }
        }
        if text.contains(": write") && job.name != "draft" {
            bad("can write");
        }
        match signing.iter().find(|(name, _, _)| *name == job.name) {
            Some((_, secrets, runs)) => signing_problems(job, secrets, runs).iter().for_each(|p| bad(p)),
            None if text.contains("secrets") || text.contains("environment:") => bad("reaches a secret"),
            None => {}
        }
        if job.name == "draft" {
            if text.contains("cargo") || text.contains("xtask") || text.contains("rustup") {
                bad("compiles with the write token");
            }
            let (needs, only) = ("    needs: [check, sign-update, verify]", "    if: startsWith(github.ref, 'refs/tags/v')");
            if !job.head.iter().any(|l| l == needs) || !job.head.iter().any(|l| l == only) {
                bad("does not wait for the checks, or drafts without a tag");
            }
        }
        // Only the two signing jobs' outputs reach the draft: it takes sign-update's files.
        if job.name == "draft"
            && text.contains("needs.")
            && !text.lines().filter(|l| l.contains("needs.")).all(|l| l.contains("needs.sign-update.outputs."))
        {
            bad("takes a value from a job that compiles");
        }
        if job.head.iter().any(|l| l.contains("if:")) && job.name != "draft" {
            bad("can be skipped");
        }
    }
    found
}

/// Everything wrong with a job that holds a key.
fn signing_problems(job: &Job, secrets: &[&str], runs: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for line in &job.head {
        let key = line.trim().split(':').next().unwrap_or_default();
        let known = ["name", "needs", "runs-on", "timeout-minutes", "outputs", "id", "sha256", "contents", "steps", "permissions"];
        if !known.contains(&key) && line != "    environment: release" {
            found.push(format!("has {line:?}"));
        }
    }
    if !job.head.iter().any(|l| l == "    environment: release") {
        found.push("is not in the release environment".into());
    }
    if job.head.iter().any(|l| l.contains("runs-on") && (l.contains("latest") || l.contains("self-hosted"))) {
        found.push("runs on no fixed image".into());
    }
    if job.steps.first().is_none_or(|s| s[0] != CHECKOUT) || job.steps.iter().filter(|s| s[0] == CHECKOUT).count() != 1 {
        found.push("does not check out first, once".into());
    }
    let (mut folders, mut ran) = (Vec::new(), Vec::new());
    for step in &job.steps {
        let value = |key: &str| step.iter().find_map(|l| l.trim_start().strip_prefix(key));
        if step[0] == CHECKOUT || step[0] == UPLOAD {
            continue;
        }
        if step[0] == DOWNLOAD {
            // By ID alone, into a new folder of its own under RUNNER_TEMP. merge-multiple: the
            // files go there whatever the artifact is called.
            let id = value("artifact-ids: ${{ needs.").and_then(|v| v.strip_suffix(".outputs.id }}"));
            let folder = value("path: ${{ runner.temp }}/").unwrap_or_default();
            let plain = !folder.is_empty() && folder.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
            let taken = ["minisign", "signed", "release"].contains(&folder) || folders.contains(&folder);
            if id.is_none() || !plain || taken || value("merge-multiple: ") != Some("true") || step.len() != 5 {
                found.push(format!("downloads carelessly: {step:?}"));
            }
            folders.push(folder);
            continue;
        }
        // A step of ours: one known script, nothing pasted into its text, its values in env.
        let Some(at) = step.iter().position(|l| l == "        run: |") else {
            found.push(format!("does something else: {}", step[0].trim()));
            continue;
        };
        ran.extend(step[at + 1..].iter().map(|l| l.trim()));
        for line in &step[..at] {
            let t = line.trim();
            let named = t.starts_with("- name: ") || t == "id: sign" || t == "env:";
            let secret = secrets.iter().any(|s| t == format!("{s}: ${{{{ secrets.{s} }}}}"));
            let sum = t.split_once(": ${{ needs.").is_some_and(|(k, v)| k.ends_with("SHA256") && v.ends_with(".outputs.sha256 }}"));
            if !(named || secret || sum) {
                found.push(format!("has {t:?}"));
            }
        }
    }
    if ran != runs {
        found.push(format!("runs {ran:?}"));
    }
    let text = job.text();
    for s in secrets {
        if text.matches(&format!("secrets.{s} ")).count() != 1 {
            found.push(format!("reads {s} other than once"));
        }
    }
    found
}

#[test]
fn the_release_keeps_its_keys_apart() {
    let (_, jobs) = read(&release());
    let names: Vec<_> = jobs.iter().map(|j| j.name.as_str()).collect();
    assert_eq!(names, ["check", "compile-mac", "compile-windows", "compile-linux", "sign-mac", "sign-update", "verify", "draft"]);
    assert!(jobs.iter().all(|j| !j.steps.is_empty()), "every job's steps were read");
    assert_eq!(problems(&release()), Vec::<String>::new());
}

/// No other workflow can reach the keys.
#[test]
fn only_the_release_names_a_secret() {
    for entry in std::fs::read_dir(workflows()).unwrap() {
        let path = entry.unwrap().path();
        if path.ends_with("release.yml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let code: Vec<_> = text.lines().filter(|l| !l.trim_start().starts_with('#')).collect();
        assert!(!code.iter().any(|l| l.contains("secrets.") || l.contains("secrets[") || l.contains("environment:")), "{}", path.display());
    }
}

/// Each change here is one the tests above must refuse.
#[test]
fn a_careless_change_is_refused() {
    let good = release();
    let sign_mac = "    name: sign and notarize (macOS)\n";
    let first = |from: &str, to: &str| (from.to_string(), to.to_string());
    let after = |line: &str, add: &str| (line.to_string(), format!("{line}{add}"));
    let minisign = "          bash scripts/release/install-minisign.sh \"$RUNNER_TEMP/minisign\"\n";
    let changes = [
        // Something compiled, or another command, beside a key.
        after(minisign, "          cargo xtask version\n"),
        after(minisign, "          bash target/debug/xtask\n"),
        first("      - name: minisign\n", "      - run: make\n      - name: minisign\n"),
        first("      - name: minisign\n", "      - uses: ./.github/actions/x\n      - name: minisign\n"),
        // A value from another job pasted into a command.
        first("--sha256 \"$SHA256\" --out \"$RUNNER_TEMP/signed\"", "--sha256 ${{ needs.compile-mac.outputs.sha256 }} --out \"$RUNNER_TEMP/signed\""),
        // A download into the checkout, RUNNER_TEMP, minisign's folder or another's, by name, or
        // where its own name says.
        first("${{ runner.temp }}/compiled-mac\n", "compiled-mac\n"),
        first("${{ runner.temp }}/compiled-mac\n", "${{ github.workspace }}\n"),
        first("${{ runner.temp }}/compiled-mac\n", "${{ runner.temp }}\n"),
        first("${{ runner.temp }}/compiled-mac\n", "${{ runner.temp }}/\n"),
        first("${{ runner.temp }}/compiled-mac\n", "${{ runner.temp }}/../x\n"),
        first("${{ runner.temp }}/compiled-linux\n", "${{ runner.temp }}/minisign\n"),
        first("${{ runner.temp }}/compiled-linux\n", "${{ runner.temp }}/compiled-windows\n"),
        first("artifact-ids: ${{ needs.compile-mac.outputs.id }}\n", "name: compiled-mac\n"),
        first("artifact-ids: ${{ needs.compile-mac.outputs.id }}\n", "pattern: compiled-*\n"),
        first("          merge-multiple: true\n", ""),
        after("          merge-multiple: true\n", "          digest-mismatch: ignore\n"),
        // Another commit, or the token kept.
        first("          ref: ${{ github.sha }}\n", "          ref: ${{ needs.check.outputs.ref }}\n"),
        first("          persist-credentials: false\n", ""),
        // A key or a permission in the wrong place.
        after("    name: compile (macOS)\n", "    environment: release\n"),
        after("    name: the finished release works\n", "    env:\n      K: ${{ secrets.CERT_PASSWORD }}\n"),
        after("          GH_TOKEN: ${{ github.token }}\n", "          K: ${{ secrets.CERT_PASSWORD }}\n"),
        after("          LINUX_SHA256: ${{ needs.compile-linux.outputs.sha256 }}\n", "          CERT_PASSWORD: ${{ secrets.CERT_PASSWORD }}\n"),
        after(sign_mac, "    env:\n      X: y\n"),
        after(sign_mac, "    if: always()\n"),
        after(sign_mac, "    container: x\n"),
        first("    environment: release\n", ""),
        first("permissions:\n  contents: read\n", "permissions: write-all\n"),
        first("    permissions:\n      contents: read\n", "    permissions:\n      contents: write\n"),
        first("    runs-on: macos-15\n", "    runs-on: macos-latest\n"),
        // A release that skips a secret or a check, or a draft of something else.
        first("          CERT_PASSWORD: ${{ secrets.CERT_PASSWORD }}\n", ""),
        first("--tar \"$RUNNER_TEMP/compiled-mac/app.tar\"", "--rehearse --tar \"$RUNNER_TEMP/compiled-mac/app.tar\""),
        first("    needs: [check, sign-update, verify]\n", "    needs: [check, sign-update]\n"),
        first("    if: startsWith(github.ref, 'refs/tags/v')\n", ""),
        after("          tag=\"v$version\"\n", "          cargo xtask version\n"),
        first("  workflow_dispatch:\n", "  workflow_dispatch:\n    inputs:\n      tag:\n"),
    ];
    for (from, to) in changes {
        assert!(good.contains(&from), "not in release.yml: {from}");
        let bad = good.replacen(&from, &to, 1);
        // A change that breaks reading the file at all is refused too.
        let refused = std::panic::catch_unwind(|| problems(&bad)).map_or(true, |p| !p.is_empty());
        // The first of some lines is another job's, so also try the last.
        let at = good.rfind(&from).unwrap();
        let last = format!("{}{to}{}", &good[..at], &good[at + from.len()..]);
        let refused_last = std::panic::catch_unwind(|| problems(&last)).map_or(true, |p| !p.is_empty());
        assert!(refused || refused_last, "not refused: {from:?} -> {to:?}");
    }
}
