//! Parsing of `git status --porcelain=v2 --branch` output.

use project_scan::git::{parse_status, without_credentials};

#[test]
fn clean_branch_with_upstream() {
    let state = parse_status(
        "# branch.oid 1234\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +3 -1\n",
    );
    assert_eq!(state.branch.as_deref(), Some("main"));
    assert_eq!((state.ahead, state.behind), (Some(3), Some(1)));
    assert!(!state.dirty);
}

#[test]
fn no_upstream_means_unknown_ahead_behind() {
    let state = parse_status("# branch.oid 1234\n# branch.head topic\n");
    assert_eq!((state.ahead, state.behind), (None, None));
}

#[test]
fn detached_head_has_no_branch() {
    let state = parse_status("# branch.oid 1234\n# branch.head (detached)\n");
    assert_eq!(state.branch, None);
}

#[test]
fn any_entry_line_is_dirty() {
    for line in ["1 .M N... 100644 100644 100644 a b src/x.rs", "? new.txt"] {
        let state = parse_status(&format!("# branch.head main\n{line}\n"));
        assert!(state.dirty, "{line}");
    }
}

#[test]
fn junk_does_not_panic() {
    let state = parse_status("# branch.ab nonsense\n# branch.ab +x -y\n\n");
    assert_eq!((state.ahead, state.behind), (None, None));
}

#[test]
fn http_credentials_never_reach_the_catalog() {
    for (url, want) in [
        (
            "https://user:s3cret@github.com/o/r.git",
            "https://github.com/o/r.git",
        ),
        ("https://ghp_token@github.com/o/r", "https://github.com/o/r"),
        (
            "http://u:p@host.example:8080/o/r",
            "http://host.example:8080/o/r",
        ),
        ("https://github.com/o/r@v2", "https://github.com/o/r@v2"),
        ("git@github.com:o/r.git", "git@github.com:o/r.git"),
        (
            "ssh://git@github.com/o/r.git",
            "ssh://git@github.com/o/r.git",
        ),
        ("", ""),
    ] {
        assert_eq!(without_credentials(url), want, "{url}");
    }
}
