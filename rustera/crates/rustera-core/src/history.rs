//! Browsing history, newest entries last.

const LIMIT: usize = 10_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub time: u64,
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    entries: Vec<Entry>,
    next_id: u64,
}

impl History {
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Records a visit. Repeating the newest URL only refreshes it.
    pub fn visit(&mut self, url: &str, title: &str, time: u64) {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return;
        }
        if let Some(last) = self.entries.last_mut() {
            if last.url == url {
                last.time = time;
                if !title.is_empty() {
                    last.title = title.to_string();
                }
                return;
            }
        }
        self.next_id += 1;
        self.entries.push(Entry {
            id: self.next_id,
            time,
            url: url.into(),
            title: title.into(),
        });
        if self.entries.len() > LIMIT {
            self.entries.remove(0);
        }
    }

    pub fn set_title(&mut self, url: &str, title: &str) {
        if let Some(e) = self.entries.iter_mut().rev().find(|e| e.url == url) {
            e.title = title.to_string();
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
    }

    /// Removes entries made at or after `since`.
    pub fn clear_since(&mut self, since: u64) {
        self.entries.retain(|e| e.time < since);
    }

    /// Newest first, matching every word of the query, one result per URL.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&Entry> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut seen = std::collections::HashSet::new();
        self.entries
            .iter()
            .rev()
            .filter(|e| {
                let hay = format!("{} {}", e.url, e.title).to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .filter(|e| seen.insert(e.url.as_str()))
            .take(limit)
            .collect()
    }

    pub fn rows(&self) -> Vec<Vec<String>> {
        self.entries
            .iter()
            .map(|e| vec![e.time.to_string(), e.url.clone(), e.title.clone()])
            .collect()
    }

    pub fn from_rows(rows: &[Vec<String>]) -> Self {
        let mut h = History::default();
        for row in rows {
            let [time, url, title] = row.as_slice() else {
                continue;
            };
            let Ok(time) = time.parse() else { continue };
            h.next_id += 1;
            h.entries.push(Entry {
                id: h.next_id,
                time,
                url: url.clone(),
                title: title.clone(),
            });
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visit_search_clear() {
        let mut h = History::default();
        h.visit("https://rust-lang.org", "Rust", 10);
        h.visit("https://rust-lang.org", "", 11);
        h.visit("https://example.com", "Пример", 20);
        h.visit("rustera://settings", "x", 21);
        assert_eq!(h.entries().len(), 2);
        assert_eq!(h.search("пример", 5)[0].url, "https://example.com");
        assert_eq!(h.search("", 5).len(), 2);
        h.clear_since(15);
        assert_eq!(h.entries().len(), 1);
        assert_eq!(History::from_rows(&h.rows()).entries()[0].title, "Rust");
    }
}
