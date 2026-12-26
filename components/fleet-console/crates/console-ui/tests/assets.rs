//! The embedded UI files: every file the page references is
//! served, and nothing else is.

use console_ui::asset;

#[test]
fn index_and_every_file_it_references_are_served() {
    let (content_type, index) = asset("/").expect("index");
    assert!(content_type.starts_with("text/html"));
    for path in ["/assets/app.css", "/assets/app.js"] {
        assert!(index.contains(path), "{path} referenced by the page");
        assert!(asset(path).is_some(), "{path} served");
    }
    let (content_type, app) = asset("/assets/app.js").expect("app.js");
    assert!(content_type.starts_with("text/javascript"));
    for module in [
        "/assets/util.js",
        "/assets/projects.js",
        "/assets/systems.js",
    ] {
        assert!(
            app.contains(module) || asset("/assets/projects.js").expect("js").1.contains(module)
        );
        assert!(asset(module).is_some(), "{module} served");
    }
}

#[test]
fn unknown_paths_are_not_served() {
    for path in [
        "",
        "/index.html",
        "/assets/",
        "/assets/../Cargo.toml",
        "/etc/passwd",
    ] {
        assert!(asset(path).is_none(), "{path:?}");
    }
}

#[test]
fn the_page_loads_nothing_from_other_hosts_and_has_no_inline_script() {
    for path in [
        "/",
        "/assets/app.css",
        "/assets/app.js",
        "/assets/util.js",
        "/assets/projects.js",
        "/assets/systems.js",
    ] {
        let (_, text) = asset(path).expect("served");
        assert!(
            !text.contains("http://") && !text.contains("https://"),
            "{path} names another host"
        );
        assert!(
            !text.contains("innerHTML"),
            "{path} must not build HTML from data"
        );
        // The content security policy refuses style attributes.
        assert!(
            !text.contains("style=") && !text.contains("style: `"),
            "{path} sets a style attribute"
        );
    }
    let (_, index) = asset("/").expect("index");
    assert_eq!(index.matches("<script").count(), 1);
    assert!(index.contains("<script type=\"module\" src=\"/assets/app.js\"></script>"));
}
