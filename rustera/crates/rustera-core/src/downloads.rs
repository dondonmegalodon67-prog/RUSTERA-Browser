//! Download list and safe target file names.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub id: u64,
    pub url: String,
    pub path: String,
    pub state: State,
}

#[derive(Debug, Clone, Default)]
pub struct Downloads {
    items: Vec<Download>,
    next_id: u64,
}

/// Removes characters and names that Windows does not allow.
pub fn sanitize(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            // Bidirectional controls can disguise a file extension.
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim_matches([' ', '.']);
    if cleaned.is_empty() {
        return "download".into();
    }
    let chars: Vec<char> = cleaned.chars().collect();
    let cleaned: String = if chars.len() > 180 {
        // Keep the end so the extension survives.
        chars[chars.len() - 180..].iter().collect()
    } else {
        cleaned.to_string()
    };
    let stem = cleaned
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if reserved {
        format!("_{cleaned}")
    } else {
        cleaned
    }
}

/// A path in `dir` that does not overwrite an existing or running download.
pub fn unique_path(dir: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let name = sanitize(name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    let mut path = dir.join(&name);
    let mut n = 1;
    while taken(&path) {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    path
}

impl Downloads {
    pub fn items(&self) -> &[Download] {
        &self.items
    }

    pub fn start(&mut self, url: &str, path: &str) {
        self.next_id += 1;
        self.items.push(Download {
            id: self.next_id,
            url: url.into(),
            path: path.into(),
            state: State::Running,
        });
    }

    /// Marks the matching running download. The path wins over the URL.
    pub fn finish(&mut self, url: &str, path: Option<&str>, success: bool) {
        let running = |d: &Download| d.state == State::Running;
        let at = path
            .and_then(|p| self.items.iter().position(|d| running(d) && d.path == p))
            .or_else(|| self.items.iter().position(|d| running(d) && d.url == url));
        if let Some(i) = at {
            self.items[i].state = if success { State::Done } else { State::Failed };
        }
    }

    pub fn clear_finished(&mut self) {
        self.items.retain(|d| d.state == State::Running);
    }

    pub fn rows(&self) -> Vec<Vec<String>> {
        self.items
            .iter()
            .map(|d| {
                // A download still running at exit did not complete.
                let state = if d.state == State::Done {
                    "done"
                } else {
                    "failed"
                };
                vec![d.url.clone(), d.path.clone(), state.into()]
            })
            .collect()
    }

    pub fn from_rows(rows: &[Vec<String>]) -> Self {
        let mut all = Downloads::default();
        for row in rows {
            let [url, path, state] = row.as_slice() else {
                continue;
            };
            all.start(url, path);
            all.finish(url, Some(path), state == "done");
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize("../../Windows/evil.exe"), "evil.exe");
        assert_eq!(sanitize("a:b?.txt"), "a_b_.txt");
        assert_eq!(sanitize("CON.txt"), "_CON.txt");
        assert_eq!(sanitize("com1"), "_com1");
        assert_eq!(sanitize("report. "), "report");
        assert_eq!(sanitize(".."), "download");
        assert_eq!(sanitize("x\u{202e}fdp.exe"), "x_fdp.exe");
        let long = format!("{}.pdf", "я".repeat(400));
        assert!(sanitize(&long).ends_with(".pdf"));
        assert!(sanitize(&long).chars().count() <= 180);
    }

    #[test]
    fn avoids_overwriting() {
        let dir = Path::new("/d");
        let p = unique_path(dir, "a.zip", |p| {
            p.ends_with("a.zip") || p.ends_with("a (1).zip")
        });
        assert_eq!(p, dir.join("a (2).zip"));
    }

    #[test]
    fn finish_and_persist() {
        let mut d = Downloads::default();
        d.start("u", "p1");
        d.start("u", "p2");
        d.finish("u", Some("p2"), true);
        assert_eq!(d.items()[1].state, State::Done);
        assert_eq!(d.items()[0].state, State::Running);
        let r = Downloads::from_rows(&d.rows());
        assert_eq!(r.items()[0].state, State::Failed);
        d.clear_finished();
        assert_eq!(d.items().len(), 1);
    }
}
