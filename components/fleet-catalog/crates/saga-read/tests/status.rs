//! Saga status reading over records the tests write. Every test
//! gets its own temp directory.

use std::path::{Path, PathBuf};

use saga_read::{SagaError, read};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-read-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("has parent")).expect("dirs created");
    std::fs::write(path, text).expect("file written");
}

fn saga(repo: &Path, current: u32) {
    write(
        &repo.join(".agentrail/saga.toml"),
        &format!(
            "name = \"linux-telemetry\"\nstatus = \"active\"\ncurrent_step = {current}\n\
             created_at = \"2026-12-15T16:44:49\"\nplan_file = \".agentrail/plan.md\"\n\
             retroactive = false\nsome_future_field = [1, 2]\n"
        ),
    );
}

fn step(repo: &Path, dir: &str, number: u32, slug: &str, status: &str) {
    write(
        &repo.join(".agentrail/steps").join(dir).join("step.toml"),
        &format!(
            "number = {number}\nslug = \"{slug}\"\nstatus = \"{status}\"\n\
             description = \"x\"\nrole = \"production\"\ncontext_files = []\ncommits = []\n"
        ),
    );
}

#[test]
fn no_agentrail_directory_is_none() {
    assert_eq!(read(&tmp("none")).expect("reads"), None);
}

#[test]
fn reads_saga_and_current_step_ignoring_unknown_fields() {
    let repo = tmp("basic");
    saga(&repo, 9);
    step(
        &repo,
        "008-mac-wear-capture",
        8,
        "mac-wear-capture",
        "completed",
    );
    step(
        &repo,
        "009-fleet-wear-baseline",
        9,
        "fleet-wear-baseline",
        "in-progress",
    );
    let status = read(&repo).expect("reads").expect("has saga");
    assert_eq!(status.name, "linux-telemetry");
    assert_eq!(status.status, "active");
    assert_eq!(status.current_step, 9);
    assert_eq!(status.step_slug.as_deref(), Some("fleet-wear-baseline"));
    assert_eq!(status.step_status.as_deref(), Some("in-progress"));
}

#[test]
fn missing_step_record_leaves_step_unknown() {
    let repo = tmp("nostep");
    saga(&repo, 4);
    let status = read(&repo).expect("reads").expect("has saga");
    assert_eq!(status.current_step, 4);
    assert_eq!((status.step_slug, status.step_status), (None, None));
}

#[test]
fn shared_step_number_prefers_the_one_in_progress() {
    let repo = tmp("shared");
    saga(&repo, 45);
    step(&repo, "045-drives-report", 45, "drives-report", "completed");
    step(&repo, "045-sudoku-demo", 45, "sudoku-demo", "in-progress");
    let status = read(&repo).expect("reads").expect("has saga");
    assert_eq!(status.step_slug.as_deref(), Some("sudoku-demo"));
}

#[test]
fn malformed_step_record_is_skipped() {
    let repo = tmp("badstep");
    saga(&repo, 2);
    write(
        &repo.join(".agentrail/steps/002-x/step.toml"),
        "number = \"two\"",
    );
    let status = read(&repo).expect("reads").expect("has saga");
    assert_eq!(status.step_slug, None);
}

#[test]
fn malformed_saga_file_is_a_parse_error() {
    let repo = tmp("badsaga");
    write(&repo.join(".agentrail/saga.toml"), "name = 3\n");
    let err = read(&repo).expect_err("must fail");
    assert!(matches!(err, SagaError::Parse { .. }), "{err}");
    assert!(err.to_string().contains("saga.toml"), "{err}");
}

#[test]
fn reading_leaves_the_record_untouched() {
    let repo = tmp("readonly");
    saga(&repo, 1);
    step(&repo, "001-a", 1, "a", "pending");
    let list = |dir: &Path| {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .expect("lists")
            .flatten()
            .map(|e| e.file_name())
            .collect();
        names.sort();
        names
    };
    let before = list(&repo.join(".agentrail"));
    let text = std::fs::read_to_string(repo.join(".agentrail/saga.toml")).expect("reads");
    read(&repo).expect("reads");
    assert_eq!(list(&repo.join(".agentrail")), before);
    assert_eq!(
        std::fs::read_to_string(repo.join(".agentrail/saga.toml")).expect("reads"),
        text
    );
}
