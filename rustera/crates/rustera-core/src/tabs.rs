//! Tab list: ordering, pinning, activation and reopening closed tabs.

pub const NEW_TAB: &str = "rustera://newtab";
const CLOSED_LIMIT: usize = 25;

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub private: bool,
    pub loading: bool,
    /// True once an engine view exists for the tab.
    pub has_view: bool,
    pub zoom: u32,
}

impl Tab {
    pub fn is_internal(&self) -> bool {
        self.url.starts_with("rustera://")
    }
}

/// Always holds at least one tab; pinned tabs stay in front.
#[derive(Debug, Clone)]
pub struct Tabs {
    list: Vec<Tab>,
    active: u64,
    next_id: u64,
    closed: Vec<(String, String)>,
}

impl Default for Tabs {
    fn default() -> Self {
        let mut tabs = Tabs {
            list: Vec::new(),
            active: 0,
            next_id: 1,
            closed: Vec::new(),
        };
        tabs.open(NEW_TAB, false);
        tabs
    }
}

impl Tabs {
    pub fn all(&self) -> &[Tab] {
        &self.list
    }
    pub fn active_id(&self) -> u64 {
        self.active
    }
    pub fn active(&self) -> &Tab {
        self.get(self.active).expect("active tab exists")
    }
    pub fn get(&self, id: u64) -> Option<&Tab> {
        self.list.iter().find(|t| t.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.list.iter_mut().find(|t| t.id == id)
    }
    fn index(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|t| t.id == id)
    }
    fn pinned_count(&self) -> usize {
        self.list.iter().filter(|t| t.pinned).count()
    }

    pub fn open(&mut self, url: &str, private: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Tab {
            id,
            url: url.to_string(),
            title: String::new(),
            pinned: false,
            private,
            loading: false,
            has_view: false,
            zoom: 100,
        });
        self.active = id;
        id
    }

    pub fn activate(&mut self, id: u64) -> bool {
        let found = self.index(id).is_some();
        if found {
            self.active = id;
        }
        found
    }

    /// Moves the activation by `step` positions, wrapping around.
    pub fn cycle(&mut self, step: isize) {
        let len = self.list.len() as isize;
        let at = self.index(self.active).unwrap_or(0) as isize;
        self.active = self.list[(at + step).rem_euclid(len) as usize].id;
    }

    /// Closes a tab and returns it. A new empty tab replaces the last one.
    pub fn close(&mut self, id: u64) -> Option<Tab> {
        let at = self.index(id)?;
        let tab = self.list.remove(at);
        if !tab.private && tab.url != NEW_TAB {
            self.closed.push((tab.url.clone(), tab.title.clone()));
            if self.closed.len() > CLOSED_LIMIT {
                self.closed.remove(0);
            }
        }
        if self.list.is_empty() {
            self.open(NEW_TAB, false);
        } else if self.active == id {
            self.active = self.list[at.min(self.list.len() - 1)].id;
        }
        Some(tab)
    }

    pub fn reopen(&mut self) -> Option<u64> {
        let (url, title) = self.closed.pop()?;
        let id = self.open(&url, false);
        if let Some(t) = self.get_mut(id) {
            t.title = title;
        }
        Some(id)
    }

    pub fn move_to(&mut self, id: u64, to: usize) {
        let Some(from) = self.index(id) else { return };
        let tab = self.list.remove(from);
        let pinned = self.pinned_count();
        let to = if tab.pinned {
            to.min(pinned)
        } else {
            to.clamp(pinned, self.list.len())
        };
        self.list.insert(to, tab);
    }

    pub fn toggle_pin(&mut self, id: u64) {
        let Some(from) = self.index(id) else { return };
        let mut tab = self.list.remove(from);
        tab.pinned = !tab.pinned;
        let at = self.pinned_count();
        self.list.insert(at, tab);
    }

    /// Tabs worth restoring next start: private tabs are never written.
    pub fn session_rows(&self) -> Vec<Vec<String>> {
        self.list
            .iter()
            .filter(|t| !t.private)
            .map(|t| {
                let flag = |b: bool| if b { "1" } else { "0" }.to_string();
                vec![
                    t.url.clone(),
                    t.title.clone(),
                    flag(t.pinned),
                    flag(t.id == self.active),
                ]
            })
            .collect()
    }

    pub fn restore(rows: &[Vec<String>]) -> Self {
        let mut tabs = Tabs {
            list: Vec::new(),
            active: 0,
            next_id: 1,
            closed: Vec::new(),
        };
        let mut active = None;
        for row in rows {
            let [url, title, pinned, is_active] = row.as_slice() else {
                continue;
            };
            let id = tabs.open(url, false);
            if let Some(t) = tabs.get_mut(id) {
                t.title = title.clone();
                t.pinned = pinned == "1";
            }
            if is_active == "1" {
                active = Some(id);
            }
        }
        if tabs.list.is_empty() {
            return Tabs::default();
        }
        tabs.list.sort_by_key(|t| !t.pinned);
        tabs.active = active.unwrap_or(tabs.list[0].id);
        tabs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(t: &Tabs) -> Vec<&str> {
        t.all().iter().map(|t| t.url.as_str()).collect()
    }

    #[test]
    fn close_picks_neighbour_and_never_empties() {
        let mut t = Tabs::default();
        let a = t.active_id();
        let b = t.open("https://b", false);
        let c = t.open("https://c", false);
        t.activate(b);
        t.close(b);
        assert_eq!(t.active_id(), c);
        t.close(c);
        assert_eq!(t.active_id(), a);
        t.close(a);
        assert_eq!(urls(&t), vec![NEW_TAB]);
    }

    #[test]
    fn reopen_skips_private_tabs() {
        let mut t = Tabs::default();
        let a = t.open("https://a", false);
        let p = t.open("https://secret", true);
        t.close(a);
        t.close(p);
        let id = t.reopen().unwrap();
        assert_eq!(t.get(id).unwrap().url, "https://a");
        assert!(t.reopen().is_none());
    }

    #[test]
    fn pinned_tabs_stay_in_front() {
        let mut t = Tabs::default();
        let b = t.open("https://b", false);
        let c = t.open("https://c", false);
        t.toggle_pin(c);
        assert_eq!(urls(&t)[0], "https://c");
        t.move_to(b, 0);
        assert_eq!(urls(&t)[0], "https://c");
        t.move_to(c, 99);
        assert_eq!(urls(&t)[0], "https://c");
    }

    #[test]
    fn session_roundtrip_without_private() {
        let mut t = Tabs::default();
        let a = t.open("https://a", false);
        t.open("https://secret", true);
        t.activate(a);
        let r = Tabs::restore(&t.session_rows());
        assert_eq!(urls(&r), vec![NEW_TAB, "https://a"]);
        assert_eq!(r.active().url, "https://a");
    }

    #[test]
    fn cycle_wraps() {
        let mut t = Tabs::default();
        let a = t.active_id();
        let b = t.open("https://b", false);
        t.cycle(1);
        assert_eq!(t.active_id(), a);
        t.cycle(-1);
        assert_eq!(t.active_id(), b);
    }
}
