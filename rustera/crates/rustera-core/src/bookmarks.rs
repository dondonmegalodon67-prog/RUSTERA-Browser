//! Bookmarks with folders, compatible with the HTML format every browser exports.

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub id: u64,
    pub folder: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Default)]
pub struct Bookmarks {
    items: Vec<Bookmark>,
    next_id: u64,
}

fn allowed(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    ["http://", "https://", "file://"]
        .iter()
        .any(|s| u.starts_with(s))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn html_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

impl Bookmarks {
    pub fn items(&self) -> &[Bookmark] {
        &self.items
    }

    pub fn find(&self, url: &str) -> Option<&Bookmark> {
        self.items.iter().find(|b| b.url == url)
    }

    /// Adds a bookmark unless the URL is unsupported or already in that folder.
    pub fn add(&mut self, folder: &str, title: &str, url: &str) -> bool {
        if !allowed(url)
            || self
                .items
                .iter()
                .any(|b| b.url == url && b.folder == folder)
        {
            return false;
        }
        self.next_id += 1;
        self.items.push(Bookmark {
            id: self.next_id,
            folder: folder.trim().into(),
            title: if title.trim().is_empty() {
                url.into()
            } else {
                title.trim().into()
            },
            url: url.into(),
        });
        true
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|b| b.id != id);
    }

    pub fn update(&mut self, id: u64, folder: &str, title: &str, url: &str) -> bool {
        if !allowed(url) {
            return false;
        }
        match self.items.iter_mut().find(|b| b.id == id) {
            Some(b) => {
                b.folder = folder.trim().into();
                b.title = title.trim().into();
                b.url = url.into();
                true
            }
            None => false,
        }
    }

    pub fn export_html(&self) -> String {
        let mut folders: Vec<&str> = Vec::new();
        for b in &self.items {
            if !folders.contains(&b.folder.as_str()) {
                folders.push(&b.folder);
            }
        }
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
        );
        for folder in folders {
            if !folder.is_empty() {
                out.push_str(&format!("<DT><H3>{}</H3>\n<DL><p>\n", html_escape(folder)));
            }
            for b in self.items.iter().filter(|b| b.folder == folder) {
                out.push_str(&format!(
                    "<DT><A HREF=\"{}\">{}</A>\n",
                    html_escape(&b.url),
                    html_escape(&b.title)
                ));
            }
            if !folder.is_empty() {
                out.push_str("</DL><p>\n");
            }
        }
        out.push_str("</DL><p>\n");
        out
    }

    /// Imports a Netscape bookmark file. Nested folders become "A/B".
    /// Returns the number of bookmarks added.
    pub fn import_html(&mut self, html: &str) -> usize {
        // ASCII lowercasing keeps byte offsets identical to the original.
        let lower = html.to_ascii_lowercase();
        let mut stack: Vec<Option<String>> = Vec::new();
        let mut pending: Option<String> = None;
        let mut added = 0;
        let mut at = 0;
        while let Some(found) = lower[at..].find('<') {
            let start = at + found;
            let Some(end) = lower[start..].find('>').map(|e| start + e) else {
                break;
            };
            let tag = &lower[start + 1..end];
            at = end + 1;
            let text_until = |close: &str| -> String {
                let stop = lower[at..].find(close).map(|p| at + p).unwrap_or(at);
                html_unescape(html[at..stop].trim())
            };
            if tag == "h3" || tag.starts_with("h3 ") {
                pending = Some(text_until("</h3>"));
            } else if tag == "dl" || tag.starts_with("dl ") {
                stack.push(pending.take());
            } else if tag == "/dl" {
                stack.pop();
            } else if tag.starts_with("a ") {
                let Some(h) = tag.find("href=\"") else {
                    continue;
                };
                let from = start + 1 + h + 6;
                let Some(len) = html[from..end].find('"') else {
                    continue;
                };
                let url = html_unescape(&html[from..from + len]);
                let folder: Vec<&str> = stack.iter().flatten().map(String::as_str).collect();
                if self.add(&folder.join("/"), &text_until("</a>"), &url) {
                    added += 1;
                }
            }
        }
        added
    }

    pub fn rows(&self) -> Vec<Vec<String>> {
        self.items
            .iter()
            .map(|b| vec![b.folder.clone(), b.title.clone(), b.url.clone()])
            .collect()
    }

    pub fn from_rows(rows: &[Vec<String>]) -> Self {
        let mut all = Bookmarks::default();
        for row in rows {
            if let [folder, title, url] = row.as_slice() {
                all.add(folder, title, url);
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_import_roundtrip() {
        let mut a = Bookmarks::default();
        assert!(a.add("", "A & <B>", "https://a.example/?x=1&y=2"));
        assert!(a.add("Работа", "Док", "https://b.example"));
        let mut b = Bookmarks::default();
        assert_eq!(b.import_html(&a.export_html()), 2);
        assert_eq!(a.rows(), b.rows());
    }

    #[test]
    fn imports_nested_folders_and_rejects_scripts() {
        let html = r#"<DL><p><DT><H3 ADD_DATE="1">A</H3><DL><p><DT><H3>B</H3><DL><p>
        <DT><A HREF="https://X.example/Path" ADD_DATE="2">x</A></DL><p></DL><p>
        <DT><A HREF="javascript:alert(1)">bad</A></DL>"#;
        let mut b = Bookmarks::default();
        assert_eq!(b.import_html(html), 1);
        assert_eq!(b.items()[0].folder, "A/B");
        assert_eq!(b.items()[0].url, "https://X.example/Path");
    }

    #[test]
    fn broken_input_does_not_panic() {
        let mut b = Bookmarks::default();
        for s in [
            "<",
            "<a href=\">x",
            "<h3>ы",
            "</dl></dl>",
            "<a href=\"https://ok",
            "ы<a >ж",
        ] {
            b.import_html(s);
        }
    }
}
