//! The release workflow keeps its keys apart from everything that compiles: a job that holds a
//! key runs only scripts/release, on files it takes by artifact ID into folders of their own,
//! and the one job that can write to the repository holds no key.
//!
//! Everything but the compile jobs' steps is pinned, line for line, in release.pinned.yml, so
//! no edit passes unseen. The rules here hold whatever is pinned, and the compile jobs.
//!
//! A unit test, not one in `tests/`: an integration test makes `cargo test` rebuild the xtask
//! binary, which Windows can't replace while `cargo xtask ci` is running it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

const PINNED: &str = include_str!("release.pinned.yml");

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

/// Everything wrong with a workflow: what isn't as pinned, and what breaks a rule.
fn problems(workflow: &str) -> Vec<String> {
    let mut found = unpinned(workflow);
    found.extend(broken_rules(workflow));
    found
}

fn compiles(job: &Job) -> bool {
    job.name.starts_with("compile-")
}

fn unpinned(workflow: &str) -> Vec<String> {
    let ((top, jobs), (pinned_top, pinned_jobs)) = (read(workflow), read(PINNED));
    let mut found = Vec::new();
    if top != pinned_top {
        found.push("the workflow's triggers, permissions or settings are not as pinned".into());
    }
    let names = |jobs: &[Job]| jobs.iter().map(|j| j.name.clone()).collect::<Vec<_>>();
    if names(&jobs) != names(&pinned_jobs) {
        found.push(format!("the jobs are {:?}", names(&jobs)));
    }
    for (job, pinned) in jobs.iter().zip(&pinned_jobs) {
        if job.head != pinned.head || (!compiles(job) && job.steps != pinned.steps) {
            found.push(format!("{}: not as pinned", job.name));
        }
    }
    found
}

fn broken_rules(workflow: &str) -> Vec<String> {
    let mut found = Vec::new();
    for job in &read(workflow).1 {
        let text = job.text();
        let mut bad = |what: &str| found.push(format!("{}: {what}", job.name));
        let (key, write) = (text.contains("secrets") || text.contains("environment:"), text.contains(": write"));
        if key && write {
            bad("holds a key and can write");
        }
        if (key || write) && ["cargo", "rustup", "rustc", "xtask", "target/"].iter().any(|word| text.contains(word)) {
            bad("compiles, or runs what was compiled, with a key or the write token");
        }
        if job.steps.first().is_none_or(|s| s[0] != CHECKOUT) {
            bad("does not check out first");
        }
        let mut folders = Vec::new();
        for step in &job.steps {
            if step[0].contains("uses:") && ![CHECKOUT, DOWNLOAD, UPLOAD].contains(&step[0].as_str()) {
                bad(&format!("uses something else: {}", step[0].trim()));
            }
            if step[0] == CHECKOUT {
                let want = [CHECKOUT, "        with:", "          ref: ${{ github.sha }}", "          persist-credentials: false"];
                if !step.iter().take(4).eq(want) || step.iter().skip(4).any(|l| l != "          fetch-depth: 0") {
                    bad("checks out something else");
                }
            } else if step[0] == DOWNLOAD {
                // By ID alone, into a new folder of its own under RUNNER_TEMP. merge-multiple:
                // the files go there whatever the artifact is called.
                let value = |key: &str| step.iter().find_map(|l| l.trim_start().strip_prefix(key));
                let id = value("artifact-ids: ${{ needs.").and_then(|v| v.strip_suffix(".outputs.id }}"));
                let folder = value("path: ${{ runner.temp }}/").unwrap_or_default().to_string();
                let plain = !folder.is_empty() && folder.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
                // Folders the jobs' own steps make.
                let taken = ["minisign", "signed", "release", "dist"].contains(&folder.as_str()) || folders.contains(&folder);
                if id.is_none() || !plain || taken || value("merge-multiple: ") != Some("true") || step.len() != 5 {
                    bad(&format!("downloads carelessly: {step:?}"));
                }
                folders.push(folder);
            }
            // A value is never pasted into a command's text: it goes through env.
            if let Some(run) = step.iter().position(|l| l.trim_start().trim_start_matches("- ").starts_with("run:"))
                && step[run..].iter().any(|l| l.contains("${{"))
            {
                bad("pastes a value into a command");
            }
            // A compile step is given nothing: no token, no secret, no other job's value.
            if compiles(job) && step[0] != CHECKOUT && step.iter().any(|l| l.contains("${{")) {
                bad("gives a compile step a value");
            }
            let skips = ["if:", "continue-on-error:"];
            if step.iter().any(|l| skips.iter().any(|k| l.trim_start().trim_start_matches("- ").starts_with(k))) {
                bad("has a step that can be skipped or fail unseen");
            }
        }
    }
    found
}

#[test]
fn the_release_keeps_its_keys_apart() {
    let (_, jobs) = read(&release());
    assert!(jobs.len() > 7 && jobs.iter().all(|j| !j.steps.is_empty()), "every job's steps were read");
    assert_eq!(problems(&release()), Vec::<String>::new());
}

/// What is wrong with any other workflow: it can reach a key, or change the repository or its
/// releases.
fn other_problems(workflow: &str) -> Vec<String> {
    let code: Vec<_> = workflow.lines().filter(|l| !l.trim_start().starts_with('#')).collect();
    let words = ["secrets", "environment:", "pull_request_target", "workflow_run", "write-all", "uses: ./", "permissions: {", "permissions: write"];
    let mut found: Vec<String> = code
        .iter()
        .filter(|l| words.iter().any(|w| l.contains(w)) || (l.contains("write") && l.contains(':') && l.trim() != "issues: write"))
        .map(|l| l.trim().to_string())
        .collect();
    if !code.windows(2).any(|w| w == ["permissions:", "  contents: read"]) {
        found.push("no permissions of its own".into());
    }
    found
}

#[test]
fn no_other_workflow_reaches_a_key_or_writes() {
    for entry in std::fs::read_dir(workflows()).unwrap() {
        let path = entry.unwrap().path();
        if path.ends_with("release.yml") {
            continue;
        }
        let good = std::fs::read_to_string(&path).unwrap();
        assert_eq!(other_problems(&good), Vec::<String>::new(), "{}", path.display());
        for (from, to) in [
            ("jobs:\n", "jobs:\n  x:\n    environment: release\n"),
            ("jobs:\n", "jobs:\n  x:\n    env:\n      K: ${{ secrets.CERT_PASSWORD }}\n"),
            ("jobs:\n", "jobs:\n  x:\n    secrets: inherit\n"),
            ("\non:\n", "\non:\n  pull_request_target:\n"),
            ("\non:\n", "\non:\n  workflow_run:\n"),
            ("  contents: read\n", "  contents: write\n"),
            ("permissions:\n  contents: read\n", ""),
            ("permissions:\n  contents: read\n", "permissions: write-all\n"),
        ] {
            assert!(good.contains(from), "{}: {from}", path.display());
            assert!(!other_problems(&good.replacen(from, to, 1)).is_empty(), "{}: {to}", path.display());
        }
    }
}

/// ci.yml compares every script the signing jobs run with method-libs' own.
#[test]
fn every_release_script_is_the_suites() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/release");
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    assert_eq!(files, ["expected.py", "install-minisign.sh", "latest.py", "sign-mac.sh", "sign-update.sh", "values.json"]);
    let ci = std::fs::read_to_string(workflows().join("ci.yml")).unwrap();
    let want = "          for script in scripts/check-crate-ages.py scripts/release/{expected.py,latest.py,sign-mac.sh,sign-update.sh,install-minisign.sh}; do
            curl -fsSL --retry 5 \"https://raw.githubusercontent.com/$libs/$METHOD_LIBS/$script\" | cmp - \"$script\"
          done\n";
    assert!(ci.contains(want), "ci.yml compares them");
}

/// Each change here, wherever its line is in release.yml, is one the tests above must refuse.
#[test]
fn a_careless_change_is_refused() {
    let good = release();
    let sign_mac = "    name: sign and notarize (macOS)\n";
    let first = |from: &str, to: &str| (from.to_string(), to.to_string());
    let after = |line: &str, add: &str| (line.to_string(), format!("{line}{add}"));
    let minisign = "          bash scripts/release/install-minisign.sh \"$RUNNER_TEMP/minisign\"\n";
    let signed_upload = "          path: ${{ runner.temp }}/signed/mac.tar\n";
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
        // Files or their SHA-256 from another job than the one that made them.
        first("${{ needs.sign-mac.outputs.id }}", "${{ needs.compile-linux.outputs.id }}"),
        first("${{ needs.sign-mac.outputs.sha256 }}", "${{ needs.compile-linux.outputs.sha256 }}"),
        first("${{ needs.compile-windows.outputs.id }}", "${{ needs.compile-linux.outputs.id }}"),
        first("${{ needs.compile-windows.outputs.sha256 }}", "${{ needs.compile-linux.outputs.sha256 }}"),
        first("${{ needs.compile-mac.outputs.id }}", "${{ needs.compile-linux.outputs.id }}"),
        first("${{ needs.compile-mac.outputs.sha256 }}", "${{ needs.compile-linux.outputs.sha256 }}"),
        first("${{ needs.sign-update.outputs.id }}", "${{ needs.compile-linux.outputs.id }}"),
        first("${{ needs.sign-update.outputs.sha256 }}", "${{ needs.compile-linux.outputs.sha256 }}"),
        // The outputs themselves, from another step.
        first("      sha256: ${{ steps.sign.outputs.sha256 }}\n", "      sha256: ${{ needs.compile-linux.outputs.sha256 }}\n"),
        first("      id: ${{ steps.upload.outputs.artifact-id }}\n", "      id: ${{ needs.compile-linux.outputs.id }}\n"),
        first("      sha256: ${{ steps.pack.outputs.sha256 }}\n", "      sha256: ${{ github.sha }}\n"),
        // An upload given a key, or taking more than the one file.
        after(signed_upload, "        env:\n          K: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}\n"),
        after(signed_upload, "        env:\n          K: ${{ secrets.CERT_PASSWORD }}\n"),
        after(signed_upload, "        env:\n          NODE_OPTIONS: --require /tmp/x.js\n"),
        first(signed_upload, "          path: ${{ runner.temp }}\n"),
        first("          path: ${{ runner.temp }}/release/release.tar\n", "          path: ${{ runner.temp }}\n"),
        after("          path: app.tar\n", "          overwrite: ${{ github.token }}\n"),
        // The draft's and verify's downloads, into the checkout or a folder in use.
        first("          path: ${{ runner.temp }}/release-files\n", "          path: .\n"),
        first("          path: ${{ runner.temp }}/release-files\n", ""),
        first("          path: ${{ runner.temp }}/release-files\n", "          path: ${{ runner.temp }}/dist\n"),
        // A check that checks nothing.
        first("          cargo xtask release-verify --dir \"$RUNNER_TEMP/dist\"\n", "          true\n"),
        first("release-verify --dir \"$RUNNER_TEMP/dist\"\n", "release-verify --dir \"$RUNNER_TEMP/dist\" --rehearsal-key x\n"),
        first("release-verify --dir \"$RUNNER_TEMP/dist\"\n", "release-verify --dir \"$RUNNER_TEMP/dist\" || true\n"),
        first("        run: cargo xtask release-check --ref \"$REF\" --sha \"$GITHUB_SHA\"\n", "        run: true\n"),
        first("          python3 -I scripts/check-crate-ages.py --release --tag \"v$version\"\n", "          true\n"),
        first(" --sha256 \"$SHA256\" --out \"$dist\"\n", " --sha256 \"$(sha256sum x)\" --out \"$dist\"\n"),
        after("        id: sign\n", "        continue-on-error: true\n"),
        after("      - name: Check the release\n", "        if: false\n"),
        after("      - name: Build the app\n", "        continue-on-error: true\n"),
        after("    name: the finished release works\n", "    continue-on-error: true\n"),
        after("    name: the finished release works\n", "    if: always()\n"),
        first("    needs: [check, sign-update]\n", "    needs: [check]\n"),
        first("    needs: [check, compile-mac]\n", "    needs: [compile-mac]\n"),
        first("    needs: check\n", ""),
        first("    if: startsWith(github.ref, 'refs/tags/v')\n", "    if: always()\n"),
        // Another way to start it, or settings for every job.
        after("on:\n", "  pull_request_target:\n"),
        after("on:\n", "  pull_request:\n"),
        after("on:\n", "  workflow_run:\n"),
        after("on:\n", "  workflow_call:\n"),
        first("      - \"v*\"\n", "      - \"*\"\n"),
        first("jobs:\n", "env:\n  BASH_ENV: x\njobs:\n"),
        first("jobs:\n", "defaults:\n  run:\n    shell: python {0}\njobs:\n"),
        first("  contents: read\n", "  contents: read\n  id-token: write\n"),
        // Another job, or a compile job that is given something.
        after("jobs:\n", "  extra:\n    environment: release\n    steps:\n"),
        first("  verify:\n", "  extra:\n    runs-on: x\n    steps:\n      - run: x\n  verify:\n"),
        after("      - name: Build the app\n", "        env:\n          T: ${{ github.token }}\n"),
        after("      - name: Build the installer\n", "        env:\n          T: ${{ toJSON(secrets) }}\n"),
        first("      - name: Build the packages\n", "      - uses: x/y@main\n      - name: Build the packages\n"),
        // Another shell or folder for a step that holds a key or the token.
        after("        id: sign\n", "        shell: bash x {0}\n"),
        after("        id: sign\n", "        working-directory: x\n"),
        after("      - name: Draft the release\n", "        working-directory: x\n"),
        after("          GH_TOKEN: ${{ github.token }}\n", "          GH_HOST: x\n"),
        first("--draft --verify-tag", "--verify-tag"),
    ];
    for (from, to) in changes {
        assert!(good.contains(&from), "not in release.yml: {from}");
        for (at, _) in good.match_indices(&from) {
            let bad = format!("{}{to}{}", &good[..at], &good[at + from.len()..]);
            // A change that breaks reading the file at all is refused too.
            let refused = std::panic::catch_unwind(|| problems(&bad)).map_or(true, |p| !p.is_empty());
            let line = good[..at].lines().count() + 1;
            assert!(refused, "not refused, at line {line}: {from:?} -> {to:?}");
        }
    }
}

/// The download rule holds even for what has been pinned.
#[test]
fn the_rules_hold_whatever_is_pinned() {
    for (from, to) in [
        ("${{ runner.temp }}/release-files\n", ".\n"),
        ("${{ runner.temp }}/compiled-mac\n", "${{ runner.temp }}\n"),
        ("          merge-multiple: true\n", ""),
        ("artifact-ids: ${{ needs.sign-update.outputs.id }}\n", "name: release-files\n"),
        ("          version=\"$(python3", "          cargo xtask x\n          version=\"$(python3"),
        ("      - name: minisign\n", "      - run: target/debug/x\n      - name: minisign\n"),
        ("      contents: write", "      K: ${{ secrets.K }}\n      contents: write"),
        ("--sha256 \"$SHA256\"", "--sha256 ${{ needs.x.outputs.sha256 }}"),
    ] {
        let good = release();
        // The last is in the draft or a signing job; the check job may compile.
        let at = good.rfind(from).unwrap_or_else(|| panic!("not in release.yml: {from}"));
        let bad = format!("{}{to}{}", &good[..at], &good[at + from.len()..]);
        assert!(!broken_rules(&bad).is_empty(), "{from:?} -> {to:?}");
    }
}
