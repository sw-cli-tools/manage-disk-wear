//! The embedded UI files, by the path a browser asks for.

/// Request path, content type, and content of every UI file.
const FILES: [(&str, &str, &str); 23] = [
    (
        "/",
        "text/html; charset=utf-8",
        include_str!("../assets/index.html"),
    ),
    (
        "/assets/app.css",
        "text/css; charset=utf-8",
        include_str!("../assets/app.css"),
    ),
    (
        "/assets/app.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/app.js"),
    ),
    (
        "/assets/util.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/util.js"),
    ),
    (
        "/assets/projects.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/projects.js"),
    ),
    (
        "/assets/systems.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/systems.js"),
    ),
    (
        "/assets/models.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/models.js"),
    ),
    (
        "/assets/status-node.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/status-node.js"),
    ),
    (
        "/assets/clipboard.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/clipboard.js"),
    ),
    (
        "/assets/colors.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/colors.js"),
    ),
    (
        "/assets/picker.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/picker.js"),
    ),
    (
        "/assets/status.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/status.js"),
    ),
    (
        "/assets/launch.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/launch.js"),
    ),
    (
        "/assets/servers.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/servers.js"),
    ),
    (
        "/assets/terminal.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/terminal.js"),
    ),
    (
        "/assets/clean.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/clean.js"),
    ),
    // Third-party terminal emulator; see assets/vendor/README.md.
    (
        "/assets/xterm.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/vendor/xterm.js"),
    ),
    (
        "/assets/addon-fit.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/vendor/addon-fit.js"),
    ),
    (
        "/assets/lookup.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/lookup.js"),
    ),
    (
        "/assets/history.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/history.js"),
    ),
    (
        "/assets/about.js",
        "text/javascript; charset=utf-8",
        include_str!("../assets/about.js"),
    ),
    (
        "/assets/favicon.svg",
        "image/svg+xml",
        include_str!("../assets/favicon.svg"),
    ),
    (
        "/assets/xterm.css",
        "text/css; charset=utf-8",
        include_str!("../assets/vendor/xterm.css"),
    ),
];

/// The content type and content served at `path`, if it is a UI
/// file. Only the listed paths exist; nothing is read from disk.
pub fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    FILES
        .iter()
        .find(|(served, _, _)| *served == path)
        .map(|(_, content_type, content)| (*content_type, *content))
}
