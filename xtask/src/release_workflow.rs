//! The release workflow never runs cargo beside a key (SUITE-STANDARDS.md §3, build before
//! secrets): in each job, no step after the first one that reads a secret may run `cargo`,
//! since a stale fingerprint would rebuild and run build scripts beside the key. Those steps
//! run the xtask binary built earlier instead.
//!
//! A unit test, not one in `tests/`: an integration test makes `cargo test` rebuild the xtask
//! binary, which Windows can't replace while `cargo xtask ci` is running it.

use std::path::Path;

/// The jobs of a workflow, each as its steps' text, from the YAML's indentation (jobs at two
/// spaces, steps at six).
fn jobs(workflow: &str) -> Vec<(String, Vec<String>)> {
    let mut jobs: Vec<(String, Vec<String>)> = Vec::new();
    let mut in_jobs = false;
    for line in workflow.lines() {
        if line == "jobs:" {
            in_jobs = true;
            continue;
        }
        if !in_jobs {
            continue;
        }
        if let Some(name) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')).filter(|n| !n.starts_with(' ') && !n.is_empty()) {
            jobs.push((name.to_string(), Vec::new()));
        } else if line.starts_with("      - ") {
            if let Some((_, steps)) = jobs.last_mut() {
                steps.push(format!("{line}\n"));
            }
        } else if line.starts_with("        ")
            && let Some(step) = jobs.last_mut().and_then(|(_, steps)| steps.last_mut())
        {
            step.push_str(line);
            step.push('\n');
        }
    }
    jobs
}

/// Whether a step runs cargo, ignoring comments.
fn runs_cargo(step: &str) -> bool {
    step.lines().filter(|l| !l.trim_start().starts_with('#')).any(|l| l.split(|c: char| !c.is_alphanumeric() && c != '-').any(|w| w == "cargo"))
}

fn violations(workflow: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (job, steps) in jobs(workflow) {
        let Some(first) = steps.iter().position(|s| s.contains("secrets.")) else { continue };
        for step in steps.iter().skip(first + 1).filter(|s| runs_cargo(s)) {
            found.push(format!("{job}: {}", step.lines().next().unwrap_or_default().trim()));
        }
    }
    found
}

/// Jobs whose own `env` does not name the build folder in the checkout. Without it, xtask
/// asks `cargo metadata` where the folder is, starting cargo beside a key.
fn jobs_without_target_dir(workflow: &str) -> Vec<String> {
    let mut missing = Vec::new();
    let mut in_jobs = false;
    let mut current: Option<(String, bool)> = None;
    fn finish(job: Option<(String, bool)>, missing: &mut Vec<String>) {
        if let Some((name, false)) = job {
            missing.push(name);
        }
    }
    for line in workflow.lines() {
        if line == "jobs:" {
            in_jobs = true;
            continue;
        }
        if !in_jobs {
            continue;
        }
        if let Some(name) = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')).filter(|n| !n.starts_with(' ') && !n.is_empty()) {
            finish(current.take(), &mut missing);
            current = Some((name.to_string(), false));
        } else if line == "      CARGO_TARGET_DIR: ${{ github.workspace }}/target"
            && let Some((_, found)) = current.as_mut()
        {
            *found = true;
        }
    }
    finish(current, &mut missing);
    missing
}

#[test]
fn every_job_names_its_build_folder() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let workflow = std::fs::read_to_string(&path).expect("release.yml");
    assert_eq!(jobs_without_target_dir(&workflow), Vec::<String>::new());
    let bad = "jobs:\n  build:\n    env:\n      CARGO_TARGET_DIR: ${{ github.workspace }}/target\n    steps:\n  sign:\n    steps:\n";
    assert_eq!(jobs_without_target_dir(bad), vec!["sign".to_string()]);
}

#[test]
fn no_cargo_after_a_secret() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let workflow = std::fs::read_to_string(&path).expect("release.yml");
    let jobs = jobs(&workflow);
    assert!(jobs.iter().any(|(name, steps)| name == "build" && steps.len() > 10), "the build job's steps were read");
    assert_eq!(violations(&workflow), Vec::<String>::new());
}

/// Checkouts, outside the check job, of anything but the commit that job checked.
fn other_checkouts(workflow: &str) -> Vec<String> {
    let jobs = jobs(workflow);
    let checkouts = jobs.iter().filter(|(job, _)| job != "check").flat_map(|(job, steps)| steps.iter().map(move |step| (job, step)));
    checkouts
        .filter(|(_, step)| step.contains("uses: actions/checkout@") && !step.lines().any(|l| l == "          ref: ${{ needs.check.outputs.ref }}"))
        .map(|(job, _)| job.clone())
        .collect()
}

#[test]
fn every_job_builds_the_commit_that_was_checked() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let workflow = std::fs::read_to_string(&path).expect("release.yml");
    assert!(workflow.matches("uses: actions/checkout@").count() > 3, "the checkouts were read");
    assert_eq!(other_checkouts(&workflow), Vec::<String>::new());
    let one = |with: &str| {
        format!(
            "jobs:\n  check:\n    steps:\n      - uses: actions/checkout@x\n  draft:\n    steps:\n      - uses: actions/checkout@x\n        with:\n{with}"
        )
    };
    assert!(other_checkouts(&one("          ref: ${{ needs.check.outputs.ref }}\n")).is_empty());
    for with in ["          ref: ${{ needs.check.outputs.tag }}\n", "          persist-credentials: false\n"] {
        assert_eq!(other_checkouts(&one(with)), ["draft"]);
    }
}

/// Method Launcher requires SHA256SUMS.minisig, so a release never goes out without it.
#[test]
fn a_release_cannot_skip_the_signature() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let workflow = std::fs::read_to_string(&path).expect("the release workflow");
    let found = jobs(&workflow);
    let job = |name: &str| found.iter().find(|(n, _)| n == name).map(|(_, steps)| steps.join("\n")).unwrap_or_default();
    let sign = job("sign");
    assert!(sign.contains("Require the update key") && sign.contains("exit 1"), "no key fails the sign job");
    assert!(!sign.contains("if: env.HAS_UPDATER_KEY"), "no signing step of the job can be skipped");
    let draft = job("draft");
    assert!(draft.contains("[ ! -s dist/SHA256SUMS.minisig ]"), "the draft checks the signature came");
    assert!(workflow.contains("needs: [check, assemble, sign]"), "the draft waits for the sign job");
}

#[test]
fn the_check_catches_cargo_after_a_secret() {
    let bad = "jobs:\n  build:\n    steps:\n      - name: Build\n        run: cargo build\n      - name: Key\n        env:\n          K: ${{ secrets.KEY }}\n        run: echo\n      - name: Package\n        run: |\n          # cargo is fine in a comment\n          cargo xtask bundle\n";
    assert_eq!(violations(bad), vec!["build: - name: Package".to_string()]);
    let good = bad.replace("cargo xtask bundle", "target/debug/xtask bundle");
    assert!(violations(&good).is_empty());
}
