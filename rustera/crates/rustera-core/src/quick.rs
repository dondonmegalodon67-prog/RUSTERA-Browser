//! Buttons for sites that the user pins to the start page.
use crate::omnibox;

pub const LIMIT: usize = 24;

#[derive(Debug, Default)]
pub struct QuickLinks {
    items: Vec<(String, String)>,
}

impl QuickLinks {
    pub fn items(&self) -> &[(String, String)] {
        &self.items
    }

    /// Adds a button, or replaces the one at `index`.
    pub fn set(
        &mut self,
        index: Option<usize>,
        title: &str,
        input: &str,
    ) -> Result<(), &'static str> {
        let url = omnibox::site(input).ok_or("url")?;
        let title = match title.trim() {
            "" => host(&url),
            t => t.to_string(),
        };
        let item = (title.chars().take(60).collect(), url);
        match index {
            Some(i) => *self.items.get_mut(i).ok_or("missing")? = item,
            None if self.items.len() < LIMIT => self.items.push(item),
            None => return Err("limit"),
        }
        Ok(())
    }

    pub fn remove(&mut self, index: usize) -> bool {
        let found = index < self.items.len();
        if found {
            self.items.remove(index);
        }
        found
    }

    pub fn move_to(&mut self, from: usize, to: usize) -> bool {
        let valid = from < self.items.len() && to < self.items.len() && from != to;
        if valid {
            let item = self.items.remove(from);
            self.items.insert(to, item);
        }
        valid
    }

    pub fn rows(&self) -> Vec<Vec<String>> {
        self.items
            .iter()
            .map(|(t, u)| vec![t.clone(), u.clone()])
            .collect()
    }

    pub fn from_rows(rows: &[Vec<String>]) -> Self {
        let mut links = QuickLinks::default();
        for row in rows {
            if let [title, url] = row.as_slice() {
                // Damaged or unsafe rows are skipped.
                let _ = links.set(None, title, url);
            }
        }
        links
    }
}

fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |p| p.1);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_and_roundtrip() {
        let mut q = QuickLinks::default();
        q.set(None, "", "www.example.com/a").unwrap();
        assert_eq!(
            q.items()[0],
            ("example.com".into(), "https://www.example.com/a".into())
        );
        q.set(None, "Два", "http://b.example").unwrap();
        for bad in [
            "javascript:alert(1)",
            "два слова",
            "file:///c:/x",
            "rustera://settings",
            "http://",
            "",
        ] {
            assert_eq!(q.set(None, "x", bad), Err("url"), "{bad}");
        }
        assert_eq!(q.set(Some(9), "x", "c.example"), Err("missing"));
        assert!(q.move_to(1, 0) && !q.move_to(0, 5));
        assert_eq!(QuickLinks::from_rows(&q.rows()).items(), q.items());
        assert!(q.remove(0) && !q.remove(3));
        for _ in 0..LIMIT {
            let _ = q.set(None, "", "c.example");
        }
        assert_eq!(q.set(None, "", "c.example"), Err("limit"));
    }
}
