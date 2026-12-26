//! Project identity: every URL form of one repository gives one id.

use std::path::Path;

use catalog_types::project::{normalize_remote, project_id};

#[test]
fn url_forms_of_one_repository_agree() {
    let want = Some("github.com/sw-cli-tools/manage-disk-wear".to_string());
    for url in [
        "git@github.com:sw-cli-tools/manage-disk-wear.git",
        "https://github.com/sw-cli-tools/manage-disk-wear",
        "https://github.com/SW-CLI-Tools/Manage-Disk-Wear.git/",
        "ssh://git@github.com:22/sw-cli-tools/manage-disk-wear.git",
        "https://user:token@github.com/sw-cli-tools/manage-disk-wear.git\n",
    ] {
        assert_eq!(normalize_remote(url), want, "{url}");
    }
}

#[test]
fn local_paths_and_junk_are_not_remote_ids() {
    for url in [
        "",
        "/srv/git/repo.git",
        "../other",
        "host:",
        "https://host/",
    ] {
        assert_eq!(normalize_remote(url), None, "{url:?}");
    }
}

#[test]
fn project_id_falls_back_to_directory_name() {
    let path = Path::new("/home/me/github/scratch-thing");
    assert_eq!(project_id(None, path), "local/scratch-thing");
    assert_eq!(project_id(Some("/srv/git/x"), path), "local/scratch-thing");
    assert_eq!(
        project_id(Some("git@h.example:o/r.git"), path),
        "h.example/o/r"
    );
    assert_eq!(project_id(None, Path::new("/")), "local/unnamed");
}
