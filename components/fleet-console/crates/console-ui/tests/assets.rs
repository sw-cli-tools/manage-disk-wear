//! The embedded UI files: every file the page references is
//! served, and nothing else is.

use console_ui::asset;

/// The files written for this project (not the vendored ones).
const OWN: [&str; 19] = [
    "/",
    "/assets/app.css",
    "/assets/app.js",
    "/assets/util.js",
    "/assets/projects.js",
    "/assets/systems.js",
    "/assets/terminal.js",
    "/assets/picker.js",
    "/assets/clipboard.js",
    "/assets/colors.js",
    "/assets/clean.js",
    "/assets/models.js",
    "/assets/servers.js",
    "/assets/launch.js",
    "/assets/status.js",
    "/assets/status-node.js",
    "/assets/lookup.js",
    "/assets/history.js",
    "/assets/about.js",
];

/// Every `/assets/...` path a file names.
fn referenced(text: &str) -> Vec<&str> {
    text.match_indices("/assets/")
        .map(|(at, _)| {
            let rest = &text[at..];
            let end = rest.find(['"', '\'', ')', ' ', '`']).unwrap_or(rest.len());
            &rest[..end]
        })
        .collect()
}

#[test]
fn every_file_the_ui_references_is_served() {
    let (content_type, index) = asset("/").expect("index");
    assert!(content_type.starts_with("text/html"));
    let named = referenced(index);
    for path in [
        "/assets/app.css",
        "/assets/app.js",
        "/assets/xterm.js",
        "/assets/addon-fit.js",
        "/assets/xterm.css",
    ] {
        assert!(named.contains(&path), "{path} referenced by the page");
    }
    for own in OWN {
        let (_, text) = asset(own).expect("served");
        for path in referenced(text) {
            assert!(
                asset(path).is_some(),
                "{own} names {path}, which is not served"
            );
        }
    }
    assert!(
        asset("/assets/app.js")
            .expect("js")
            .0
            .starts_with("text/javascript")
    );
    assert!(
        asset("/assets/xterm.css")
            .expect("css")
            .0
            .starts_with("text/css")
    );
}

#[test]
fn unknown_paths_are_not_served() {
    for path in [
        "",
        "/index.html",
        "/assets/",
        "/assets/../Cargo.toml",
        "/assets/vendor/xterm.js",
        "/assets/LICENSE-xterm",
        "/etc/passwd",
    ] {
        assert!(asset(path).is_none(), "{path:?}");
    }
}

#[test]
fn the_page_loads_nothing_from_other_hosts_and_has_no_inline_script() {
    for path in OWN {
        let (_, text) = asset(path).expect("served");
        assert!(
            !text.contains("http://") && !text.contains("https://"),
            "{path} names another host"
        );
        assert!(
            !text.contains("innerHTML"),
            "{path} must not build HTML from data"
        );
        assert!(
            !text.contains("eval("),
            "{path} must not evaluate text as code"
        );
    }
    let (_, index) = asset("/").expect("index");
    assert_eq!(index.matches("<script").count(), 3);
    assert_eq!(
        index.matches("<script src=\"/assets/").count(),
        2,
        "vendored scripts are files"
    );
    assert!(index.contains("<script type=\"module\" src=\"/assets/app.js\"></script>"));
    assert!(!index.contains(" onclick=") && !index.contains("javascript:"));
}

#[test]
fn the_vendored_terminal_emulator_is_the_recorded_version() {
    let readme = include_str!("../assets/vendor/README.md");
    assert!(readme.contains("6.0.0") && readme.contains("0.11.0") && readme.contains("MIT"));
    assert!(
        include_str!("../assets/vendor/LICENSE-xterm").contains("Permission is hereby granted")
    );
    let (_, xterm) = asset("/assets/xterm.js").expect("xterm");
    assert!(xterm.len() > 100_000 && xterm.contains("Terminal"));
    assert!(
        !xterm.contains("sourceMappingURL"),
        "source maps are not vendored"
    );
}

/// ISSUE-15, PTY-6: the Terminal view chooses sessions with the
/// picker (search, filters, sort), not a drop-down that each
/// refresh rebuilds.
#[test]
fn the_terminal_view_chooses_sessions_with_the_picker() {
    let (_, terminal) = asset("/assets/terminal.js").expect("terminal");
    assert!(terminal.contains("/assets/picker.js"));
    assert!(!terminal.contains("el(\"select\""), "no rebuilt drop-down");
    let (_, picker) = asset("/assets/picker.js").expect("picker served");
    for part in [
        "type: \"search\"",
        "Every node",
        "Sort",
        "With an agent",
        "Escape",
        "scrollTop",
    ] {
        assert!(picker.contains(part), "picker has {part}");
    }
}

/// ISSUE-16: copy and paste go through the browser clipboard, so
/// they work between any two sessions on any nodes. A session may
/// write the clipboard (OSC 52) but never read it.
#[test]
fn the_terminal_copies_and_pastes_through_the_browser_clipboard() {
    let (_, terminal) = asset("/assets/terminal.js").expect("terminal");
    assert!(terminal.contains("/assets/clipboard.js"));
    assert!(terminal.contains("macOptionClickForcesSelection: true"));
    let (_, clipboard) = asset("/assets/clipboard.js").expect("clipboard served");
    for part in [
        "registerOscHandler(52",
        "navigator.clipboard.writeText",
        "navigator.clipboard.readText",
        "getSelection()",
        "MAX_COPY",
        "Copied",
    ] {
        assert!(clipboard.contains(part), "clipboard has {part}");
    }
    // A copy the browser holds back (no window focus) waits for the
    // next click or key in the terminal (ISSUE-16).
    assert!(clipboard.contains("export function finishPending"));
    assert!(terminal.contains("finishPending("));
    // A read request ("?") is refused, never answered.
    assert!(clipboard.contains("=== \"?\""));
    assert!(!clipboard.contains("readText().then((text) => send"));
}

/// Hosts are colored italic, one color each; projects colored
/// bold, with similar names pushed apart in hue.
#[test]
fn the_terminal_colors_hosts_and_projects() {
    let (_, picker) = asset("/assets/picker.js").expect("picker");
    let (_, terminal) = asset("/assets/terminal.js").expect("terminal");
    assert!(picker.contains("/assets/colors.js"));
    assert!(terminal.contains("/assets/colors.js"));
    let (_, colors) = asset("/assets/colors.js").expect("colors served");
    for part in [
        "export function hostColors",
        "export function projectColors",
        "export function similarity",
        "export function hostSpan",
        "export function projectSpan",
    ] {
        assert!(colors.contains(part), "colors has {part}");
    }
    // Hosts are few: each gets a plainly different named color.
    for name in [
        "red", "green", "blue", "yellow", "violet", "orange", "brown", "white",
    ] {
        assert!(
            colors.contains(&format!("[\"{name}\"")),
            "host color {name}"
        );
    }
    let (_, css) = asset("/assets/app.css").expect("css");
    assert!(css.contains(".host-name") && css.contains("font-style: italic"));
    assert!(css.contains(".project-name") && css.contains("font-weight: 700"));
}

/// The picker sorts by recent use by default: this browser keeps
/// when each session was last opened, and the chosen sort, across
/// reloads.
#[test]
fn the_picker_puts_recently_used_sessions_first() {
    let (_, picker) = asset("/assets/picker.js").expect("picker");
    let (_, terminal) = asset("/assets/terminal.js").expect("terminal");
    assert!(picker.contains(r#"["recent", "Recently used"]"#));
    assert!(picker.find(r#"["recent""#) < picker.find(r#"["node""#));
    assert!(picker.contains("export function noteUse"));
    assert!(picker.contains("localStorage"));
    assert!(terminal.contains("noteUse("));
    // The step shortcut follows recent use, so Alt+Shift+Down goes
    // back to the session used before this one, and again returns.
    assert!(picker.contains("export function lastUses"));
    assert!(terminal.contains("lastUses()"));
    assert!(terminal.contains("back to the last session"));
}

/// A checkout whose sizes are not measured yet (the node's quick
/// pass after a start) says "measuring", not "unknown".
#[test]
fn projects_say_when_sizes_are_still_being_measured() {
    let (_, projects) = asset("/assets/projects.js").expect("projects");
    assert!(projects.contains("p.measuring"));
    assert!(projects.contains(r"measuring\u2026"));
    assert!(projects.contains("from the last scan"));
}

#[test]
fn status_and_systems_show_the_build_a_node_runs() {
    let (_, status) = asset("/assets/status.js").expect("status");
    assert!(status.contains("node.build"));
    let (_, table) = asset("/assets/status-node.js").expect("status-node");
    assert!(table.contains("node.build"));
    let (_, systems) = asset("/assets/systems.js").expect("systems");
    assert!(systems.contains("facts?.host?.build"));
}

#[test]
fn systems_has_an_update_button_per_node() {
    let (_, systems) = asset("/assets/systems.js").expect("systems");
    assert!(systems.contains("/api/update/"));
    assert!(systems.contains("\"Update\""));
    assert!(systems.contains("restarting"));
}

#[test]
fn long_lists_count_rows_per_host_and_number_them() {
    let (_, colors) = asset("/assets/colors.js").expect("colors");
    assert!(colors.contains("export function perHost"));
    for path in ["/assets/projects.js", "/assets/models.js"] {
        let (_, text) = asset(path).expect(path);
        assert!(text.contains("perHost("), "{path}");
        assert!(text.contains("row-number"), "{path}");
    }
}

#[test]
fn the_page_has_a_colorful_svg_favicon() {
    let (_, index) = asset("/").expect("index");
    assert!(index.contains(r#"<link rel="icon" href="/assets/favicon.svg" type="image/svg+xml">"#));
    let (content_type, icon) = asset("/assets/favicon.svg").expect("favicon served");
    assert_eq!(content_type, "image/svg+xml");
    assert!(icon.starts_with("<svg") && icon.is_ascii());
    // Colorful: the host colors, not one shade.
    for color in ["#ff6b6b", "#5fd068", "#5c9dff", "#ffd84d"] {
        assert!(icon.contains(color), "{color}");
    }
}

#[test]
fn the_header_shows_the_icon_as_a_logo() {
    let (_, index) = asset("/").expect("index");
    // At the top left, before the title.
    assert!(index.contains("<header class=\"bar\">\n  <img class=\"logo\""));
    assert!(index.contains(r#"<img class="logo" src="/assets/favicon.svg""#));
}

#[test]
fn systems_shows_swap_allocated_and_used() {
    let (_, systems) = asset("/assets/systems.js").expect("systems");
    assert!(systems.contains("h.swap_total_bytes") && systems.contains("h.swap_used_bytes"));
    assert!(systems.contains("used of"));
}

#[test]
fn the_header_looks_up_a_stat_across_systems() {
    let (_, index) = asset("/").expect("index");
    assert!(
        index.contains(r#"list="lookup-keys""#) && index.contains(r#"<datalist id="lookup-keys">"#)
    );
    let (_, lookup) = asset("/assets/lookup.js").expect("lookup served");
    for key in [
        "\"swap\"",
        "\"memory\"",
        "\"uptime\"",
        "\"wear-used\"",
        "\"free-space\"",
        "\"gpu-memory\"",
        "\"build\"",
    ] {
        assert!(lookup.contains(key), "{key}");
    }
    // Every status indicator is offered too, from /api/status.
    assert!(lookup.contains("/api/status"));
    let (_, app) = asset("/assets/app.js").expect("app");
    assert!(app.contains("/assets/lookup.js") && app.contains("/assets/about.js"));
}

#[test]
fn the_about_dialog_names_the_build_copyright_and_license() {
    let (_, index) = asset("/").expect("index");
    assert!(index.contains(r#"<button id="about" type="button">About</button>"#));
    let (_, about) = asset("/assets/about.js").expect("about served");
    assert!(about.contains("/api/about"));
    assert!(about.contains("build(${"));
    assert!(about.contains("Copyright (c) 2026 Michael A Wright"));
    assert!(about.contains("MIT"));
}

#[test]
fn the_lookup_list_is_sorted_a_to_z() {
    let (_, lookup) = asset("/assets/lookup.js").expect("lookup");
    assert!(lookup.contains(".sort((a, b) => a.value.localeCompare(b.value))"));
}

#[test]
fn projects_show_when_each_checkout_was_last_built() {
    let (_, projects) = asset("/assets/projects.js").expect("projects");
    assert!(projects.contains(r#"key: "built", label: "Last build""#));
    assert!(projects.contains("d.built_at"));
    let (_, lookup) = asset("/assets/lookup.js").expect("lookup");
    assert!(lookup.contains("Last build"));
}

#[test]
fn lookup_draws_the_recorded_history() {
    let (kind, history) = asset("/assets/history.js").expect("history served");
    assert!(kind.starts_with("text/javascript"));
    assert!(history.contains("/api/history?metric="));
    assert!(
        history.contains("createElementNS"),
        "inline SVG, no chart library"
    );
    for metric in [
        "free_space",
        "swap_used.max",
        "memory_used.max",
        "data_written",
        "build_output",
    ] {
        assert!(history.contains(metric), "{metric}");
    }
    let (_, lookup) = asset("/assets/lookup.js").expect("lookup");
    assert!(lookup.contains("historySection(key, colors)"));
}
