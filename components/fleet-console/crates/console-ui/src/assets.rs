//! The embedded UI files, by the path a browser asks for.

/// Request path, content type, and content of every UI file.
const FILES: [(&str, &str, &str); 6] = [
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
];

/// The content type and content served at `path`, if it is a UI
/// file. Only the listed paths exist; nothing is read from disk.
pub fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    FILES
        .iter()
        .find(|(served, _, _)| *served == path)
        .map(|(_, content_type, content)| (*content_type, *content))
}
