//! File manager and Code Studio file access.
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};

use super::data;
use crate::controller::{Controller, Effect};
use crate::json::Json;

const MAX_FILE: u64 = 1024 * 1024;
const MAX_TREE: usize = 3000;
const SKIP: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".vs",
    "dist",
    "__pycache__",
];

fn io(e: std::io::Error) -> String {
    e.to_string()
}

/// A single new file or folder name valid on Windows.
fn plain_name(name: &str) -> bool {
    !name.is_empty() && crate::downloads::sanitize(name) == name
}

fn absolute(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path);
    p.is_absolute().then_some(p).ok_or_else(|| "path".into())
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if text.starts_with("//") {
        "file:"
    } else if text.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Joins a relative path and guarantees the result stays inside `root`, also
/// when links are involved.
fn inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let rel = Path::new(relative);
    if relative.is_empty() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err("path".into());
    }
    let full = root.join(rel);
    let root = root.canonicalize().map_err(io)?;
    let existing = if full.symlink_metadata().is_ok() {
        full.as_path()
    } else {
        full.parent().ok_or("path")?
    };
    if !existing.canonicalize().map_err(io)?.starts_with(&root) {
        return Err("path".into());
    }
    Ok(full)
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= MAX_TREE {
            return;
        }
        // Links are not followed.
        let Ok(kind) = e.file_type() else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        if kind.is_dir() && depth < 8 && !SKIP.contains(&name.as_str()) {
            walk(root, &e.path(), depth + 1, out);
        } else if kind.is_file() {
            if let Ok(rel) = e.path().strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn read_text(path: &Path) -> Result<String, String> {
    if std::fs::metadata(path).map_err(io)?.len() > MAX_FILE {
        return Err("large".into());
    }
    String::from_utf8(std::fs::read(path).map_err(io)?).map_err(|_| "binary".into())
}

fn fingerprint(text: &str) -> String {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    format!("{:x}", h.finish())
}

impl Controller {
    fn studio_root(&self) -> Result<PathBuf, String> {
        let rows = self.read_rows("studio.tsv")?;
        let root = rows.first().and_then(|r| r.first()).ok_or("folder")?;
        Ok(PathBuf::from(root))
    }

    fn listing(&self, path: &str) -> Result<Effect, String> {
        let dir = if path.is_empty() {
            home()
        } else {
            absolute(path)?
        };
        let mut entries: Vec<(bool, String, u64)> = std::fs::read_dir(&dir)
            .map_err(io)?
            .flatten()
            .take(2000)
            .map(|e| {
                let meta = e.metadata().ok();
                let is_dir = e.path().is_dir();
                (
                    is_dir,
                    e.file_name().to_string_lossy().into_owned(),
                    meta.map_or(0, |m| m.len()),
                )
            })
            .collect();
        entries.sort_by_key(|e| (!e.0, e.1.to_lowercase()));
        let drives = if cfg!(windows) {
            ('A'..='Z')
                .map(|l| format!("{l}:\\"))
                .filter(|d| Path::new(d).exists())
                .map(Json::Str)
                .collect()
        } else {
            Vec::new()
        };
        let s = |p: &Path| Json::str(p.to_string_lossy());
        let entries = entries
            .into_iter()
            .map(|(is_dir, name, size)| {
                Json::obj(vec![
                    ("path", s(&dir.join(&name))),
                    ("name", Json::Str(name)),
                    ("dir", Json::Bool(is_dir)),
                    ("size", Json::num(size)),
                ])
            })
            .collect();
        Ok(data(
            "files",
            Json::obj(vec![
                ("path", s(&dir)),
                ("parent", dir.parent().map_or(Json::str(""), s)),
                ("drives", Json::Arr(drives)),
                ("entries", Json::Arr(entries)),
            ]),
        ))
    }

    fn tree(&self) -> Result<Effect, String> {
        let root = self.studio_root().unwrap_or_default();
        let mut files = Vec::new();
        if root.is_dir() {
            walk(&root, &root, 0, &mut files);
        }
        Ok(data(
            "tree",
            Json::obj(vec![
                ("root", Json::str(root.to_string_lossy())),
                ("truncated", Json::Bool(files.len() >= MAX_TREE)),
                (
                    "files",
                    Json::Arr(files.into_iter().map(Json::Str).collect()),
                ),
            ]),
        ))
    }

    fn open_source(&self, relative: &str) -> Result<Effect, String> {
        let text = read_text(&inside(&self.studio_root()?, relative)?)?;
        let crlf = text.contains("\r\n");
        Ok(data(
            "file",
            Json::obj(vec![
                ("path", Json::str(relative)),
                ("version", Json::Str(fingerprint(&text))),
                ("crlf", Json::Bool(crlf)),
                ("text", Json::Str(text.replace("\r\n", "\n"))),
            ]),
        ))
    }

    pub(super) fn files(
        &mut self,
        name: &str,
        args: &[&str],
        fx: &mut Vec<Effect>,
    ) -> Result<(), String> {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        match name {
            "fs_list" => fx.push(self.listing(arg(0))?),
            "fs_mkdir" => {
                if !plain_name(arg(1)) {
                    return Err("name".into());
                }
                std::fs::create_dir(absolute(arg(0))?.join(arg(1))).map_err(io)?;
                fx.push(self.listing(arg(0))?);
            }
            "fs_rename" => {
                let from = absolute(arg(0))?;
                if !plain_name(arg(1)) {
                    return Err("name".into());
                }
                let to = from.with_file_name(arg(1));
                // Renaming must never replace another file.
                if to.symlink_metadata().is_ok() {
                    return Err("exists".into());
                }
                std::fs::rename(&from, &to).map_err(io)?;
                let parent = from.parent().ok_or("path")?.to_string_lossy().into_owned();
                fx.push(self.listing(&parent)?);
            }
            "fs_open" => {
                let url = file_url(&absolute(arg(0))?);
                self.open_tab(&url, false, fx);
                fx.push(self.render());
            }
            "fs_reveal" => {
                let path = absolute(arg(0))?;
                fx.push(Effect::ShowInFolder {
                    path: path.to_string_lossy().into_owned(),
                });
            }
            "studio_folder" => {
                let root = absolute(arg(0).trim())?;
                if !root.is_dir() {
                    return Err("folder".into());
                }
                self.write_rows("studio.tsv", &[vec![root.to_string_lossy().into_owned()]])?;
                fx.push(self.tree()?);
            }
            "studio_tree" => fx.push(self.tree()?),
            "studio_read" => fx.push(self.open_source(arg(0))?),
            // path, content, version seen when opened, CRLF flag
            "studio_save" => {
                let path = inside(&self.studio_root()?, arg(0))?;
                if fingerprint(&read_text(&path)?) != arg(2) {
                    return Err("changed".into());
                }
                let text = arg(1).replace("\r\n", "\n");
                let text = if arg(3) == "1" {
                    text.replace('\n', "\r\n")
                } else {
                    text
                };
                // Writing in place keeps permissions and links of the file.
                std::fs::write(&path, &text).map_err(io)?;
                fx.push(data(
                    "saved",
                    Json::obj(vec![
                        ("path", Json::str(arg(0))),
                        ("version", Json::Str(fingerprint(&text))),
                    ]),
                ));
            }
            "studio_new" => {
                let path = inside(&self.studio_root()?, arg(0))?;
                std::fs::File::create_new(path).map_err(io)?;
                fx.push(self.tree()?);
                fx.push(self.open_source(arg(0))?);
            }
            "studio_search" => {
                let root = self.studio_root()?;
                let query = arg(0).to_lowercase();
                if query.is_empty() {
                    return Err("empty".into());
                }
                let mut files = Vec::new();
                walk(&root, &root, 0, &mut files);
                let mut hits = Vec::new();
                'all: for file in files {
                    let Ok(text) = read_text(&root.join(&file)) else {
                        continue;
                    };
                    for (n, line) in text.lines().enumerate() {
                        if line.to_lowercase().contains(&query) {
                            hits.push(Json::obj(vec![
                                ("path", Json::str(file.as_str())),
                                ("line", Json::num(n as u64 + 1)),
                                ("text", Json::Str(line.trim().chars().take(200).collect())),
                            ]));
                            if hits.len() >= 200 {
                                break 'all;
                            }
                        }
                    }
                }
                fx.push(data("search", Json::Arr(hits)));
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    #[test]
    fn file_urls() {
        assert_eq!(
            file_url(Path::new("C:\\Мои #1\\a.pdf")),
            "file:///C:/%D0%9C%D0%BE%D0%B8%20%231/a.pdf"
        );
        assert_eq!(file_url(Path::new("/tmp/a b")), "file:///tmp/a%20b");
        assert_eq!(file_url(Path::new("\\\\srv\\s\\a")), "file://srv/s/a");
    }

    #[test]
    fn studio_stays_inside_and_detects_changes() {
        let t = Temp::new("studio");
        let root = t.0.join("p");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::write(root.join("src/a.rs"), "fn a() {}\r\n// Needle\r\n").unwrap();
        std::fs::write(root.join("target/skip"), "needle").unwrap();
        std::fs::write(t.0.join("outside"), "secret").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(t.0.join("outside"), root.join("link")).unwrap();
        let mut c = t.browser();
        let ui = scripts(&cmd(&mut c, &["studio_folder", root.to_str().unwrap()]));
        assert!(ui.contains("src/a.rs") && !ui.contains("skip") && !ui.contains("link"));
        for bad in ["../outside", "/etc/passwd", "link", "src/../../outside", ""] {
            let ui = scripts(&cmd(&mut c, &["studio_read", bad]));
            assert!(!ui.contains("secret") && ui.contains("error"), "{bad}");
        }
        assert!(scripts(&cmd(&mut c, &["studio_search", "NEEDLE"])).contains("\"line\":2"));
        let text = std::fs::read_to_string(root.join("src/a.rs")).unwrap();
        let version = fingerprint(&text);
        cmd(
            &mut c,
            &["studio_save", "src/a.rs", "new\ntext\n", &version, "1"],
        );
        assert_eq!(
            std::fs::read_to_string(root.join("src/a.rs")).unwrap(),
            "new\r\ntext\r\n"
        );
        assert!(scripts(&cmd(
            &mut c,
            &["studio_save", "src/a.rs", "x", &version, "0"]
        ))
        .contains("changed"));
        cmd(&mut c, &["studio_new", "src/b.rs"]);
        assert!(scripts(&cmd(&mut c, &["studio_new", "src/b.rs"])).contains("error"));
    }

    #[test]
    fn file_manager_never_overwrites() {
        let t = Temp::new("fm");
        std::fs::write(t.0.join("a"), "A").unwrap();
        std::fs::write(t.0.join("b"), "B").unwrap();
        let mut c = t.browser();
        let a = t.0.join("a");
        cmd(&mut c, &["fs_rename", a.to_str().unwrap(), "b"]);
        assert_eq!(std::fs::read_to_string(t.0.join("b")).unwrap(), "B");
        cmd(&mut c, &["fs_rename", a.to_str().unwrap(), "../x"]);
        assert!(a.exists());
        cmd(&mut c, &["fs_mkdir", t.0.to_str().unwrap(), "новая"]);
        assert!(scripts(&cmd(&mut c, &["fs_list", t.0.to_str().unwrap()])).contains("новая"));
    }
}
