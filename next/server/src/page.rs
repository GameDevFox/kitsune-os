//! The page a browser gets, built by Vite from `web/` into `web/dist/`, which this serves
//! from disk: `/` is its `index.html`, and `/assets/...` the files beside it. It's built
//! at startup if its sources are newer than the build, so `cargo server` stays one command.
//! A rebuild while the server runs is picked up too, as `/version` follows the files, and
//! open pages reload themselves when it changes.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// What's inside `web/` that a build depends on, besides `src/`.
const BUILD_INPUTS: [&str; 5] = ["index.html", "package.json", "package-lock.json", "vite.config.ts", "tsconfig.json"];

pub fn web_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../web")
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|metadata| metadata.modified()).ok()
}

/// The newest modification time among `path` and everything under it.
fn newest(path: &Path) -> Option<SystemTime> {
    let own = modified(path);
    let Ok(entries) = fs::read_dir(path) else { return own };
    entries.flatten().filter_map(|entry| newest(&entry.path())).chain(own).max()
}

/// Whether `dist/` is missing, or older than anything it's built from.
pub fn needs_build(web: &Path) -> bool {
    let Some(built) = modified(&web.join("dist/index.html")) else { return true };
    let sources = BUILD_INPUTS.iter().map(|name| web.join(name)).chain([web.join("src")]);
    sources.filter_map(|path| newest(&path)).any(|time| time > built)
}

fn npm(web: &Path, arguments: &[&str]) -> Result<(), String> {
    let status = Command::new("npm").args(arguments).current_dir(web).status().map_err(|error| format!("couldn't run npm: {error}"))?;
    status.success().then_some(()).ok_or(format!("npm {} failed", arguments.join(" ")))
}

/// Builds the page if it's out of date, installing its packages first if they aren't.
/// Reports what went wrong, and carries on with whatever was built before.
pub fn build_if_needed() {
    let web = web_directory();
    if !needs_build(&web) {
        return;
    }
    println!("server: building the page in {}", web.display());
    let result = if web.join("node_modules").exists() { Ok(()) } else { npm(&web, &["ci"]) }.and_then(|()| npm(&web, &["run", "build"]));
    if let Err(error) = result {
        println!("server: {error}, so the page may be old or missing");
    }
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("woff2") => "font/woff2",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

/// The file a path asks for, and its content type, or `None` if it isn't one of the page's.
/// Only plain names inside `assets/` are allowed, so nothing outside `dist/` can be reached.
pub fn file_for(path: &str) -> Option<(PathBuf, &'static str)> {
    let dist = web_directory().join("dist");
    if path == "/" {
        return Some((dist.join("index.html"), content_type("index.html")));
    }
    let name = path.strip_prefix("/assets/")?;
    let plain = !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    plain.then(|| (dist.join("assets").join(name), content_type(name)))
}

/// Identifies the built page, by each file's name, size and modification time, so an open
/// tab can tell when there's a newer one.
pub fn version() -> String {
    let dist = web_directory().join("dist");
    let mut files: Vec<PathBuf> = [dist.join("index.html")].into_iter().collect();
    if let Ok(entries) = fs::read_dir(dist.join("assets")) {
        files.extend(entries.flatten().map(|entry| entry.path()));
    }
    files.sort();
    let mut hasher = DefaultHasher::new();
    for file in files {
        file.hash(&mut hasher);
        if let Ok(metadata) = fs::metadata(&file) {
            metadata.len().hash(&mut hasher);
            metadata.modified().ok().hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_page_and_plain_asset_names_are_served() {
        assert!(file_for("/").is_some_and(|(path, kind)| path.ends_with("dist/index.html") && kind.starts_with("text/html")));
        assert!(file_for("/assets/index.js").is_some_and(|(path, kind)| path.ends_with("dist/assets/index.js") && kind.starts_with("text/javascript")));
        for path in ["/assets/../index.html", "/assets/.hidden", "/assets/", "/assets/a/b.js", "/index.js", "/assets/%2e%2e"] {
            assert_eq!(file_for(path), None, "{path}");
        }
    }

    #[test]
    fn a_build_is_needed_when_missing_or_older_than_a_source() {
        let web = std::env::temp_dir().join(format!("page-test-{}", std::process::id()));
        fs::create_dir_all(web.join("src")).unwrap();
        fs::write(web.join("src/main.tsx"), "one").unwrap();
        assert!(needs_build(&web), "nothing built yet");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::create_dir_all(web.join("dist")).unwrap();
        fs::write(web.join("dist/index.html"), "built").unwrap();
        assert!(!needs_build(&web), "built after its sources");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(web.join("src/main.tsx"), "two").unwrap();
        assert!(needs_build(&web), "a source changed since");
        fs::remove_dir_all(&web).unwrap();
    }
}
