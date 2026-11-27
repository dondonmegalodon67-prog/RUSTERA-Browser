//! User settings. There is intentionally no telemetry setting: nothing is collected.
use crate::json::Json;
use crate::store;

pub const SEARCH_ENGINES: &[(&str, &str)] = &[
    ("duckduckgo", "https://duckduckgo.com/?q=%s"),
    ("google", "https://www.google.com/search?q=%s"),
    ("bing", "https://www.bing.com/search?q=%s"),
    ("yandex", "https://yandex.ru/search/?text=%s"),
    ("brave", "https://search.brave.com/search?q=%s"),
];

/// `daily` picks another built-in picture every day, `image` is the user's own.
pub const BACKGROUNDS: &[&str] = &[
    "aurora",
    "sunset",
    "ocean",
    "forest",
    "graphite",
    "mountains",
    "north",
    "space",
    "city",
    "waves",
    "daily",
    "image",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub theme: String,
    pub language: String,
    pub accent: String,
    pub background: String,
    pub search_engine: String,
    pub compact: bool,
    pub bookmarks_bar: bool,
    pub restore_session: bool,
    pub adblock: bool,
    /// Empty means the Windows Downloads folder.
    pub download_dir: String,
    /// `scheme://host:port` of a proxy server, empty for a direct connection.
    pub proxy: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "dark".into(),
            language: "ru".into(),
            accent: "#ff7a45".into(),
            background: "aurora".into(),
            search_engine: "duckduckgo".into(),
            compact: false,
            bookmarks_bar: true,
            restore_session: true,
            adblock: true,
            download_dir: String::new(),
            proxy: String::new(),
        }
    }
}

fn is_color(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Only characters that cannot add another engine switch are accepted.
fn is_proxy(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once("://") else {
        return false;
    };
    let Some((host, port)) = rest.rsplit_once(':') else {
        return false;
    };
    ["http", "https", "socks5"].contains(&scheme)
        && !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && port.parse::<u16>().is_ok_and(|p| p > 0)
}

impl Settings {
    /// Applies one setting. Invalid keys or values are rejected.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let one_of = |list: &[&str]| list.contains(&value);
        let flag = match value {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        match key {
            "theme" if one_of(&["dark", "light", "system"]) => self.theme = value.into(),
            "language" if one_of(&["ru", "en"]) => self.language = value.into(),
            "accent" if is_color(value) => self.accent = value.into(),
            "background" if one_of(BACKGROUNDS) => self.background = value.into(),
            "search_engine" if SEARCH_ENGINES.iter().any(|e| e.0 == value) => {
                self.search_engine = value.into()
            }
            "compact" => match flag {
                Some(f) => self.compact = f,
                None => return false,
            },
            "bookmarks_bar" => match flag {
                Some(f) => self.bookmarks_bar = f,
                None => return false,
            },
            "restore_session" => match flag {
                Some(f) => self.restore_session = f,
                None => return false,
            },
            "adblock" => match flag {
                Some(f) => self.adblock = f,
                None => return false,
            },
            "download_dir" if value.is_empty() || std::path::Path::new(value).is_absolute() => {
                self.download_dir = value.into()
            }
            "proxy" if value.is_empty() || is_proxy(value) => self.proxy = value.into(),
            _ => return false,
        }
        true
    }

    pub fn search_template(&self) -> &'static str {
        SEARCH_ENGINES
            .iter()
            .find(|e| e.0 == self.search_engine)
            .map(|e| e.1)
            .unwrap_or(SEARCH_ENGINES[0].1)
    }

    fn pairs(&self) -> Vec<(&'static str, String)> {
        let b = |v: bool| if v { "1".to_string() } else { "0".to_string() };
        vec![
            ("theme", self.theme.clone()),
            ("language", self.language.clone()),
            ("accent", self.accent.clone()),
            ("background", self.background.clone()),
            ("search_engine", self.search_engine.clone()),
            ("compact", b(self.compact)),
            ("bookmarks_bar", b(self.bookmarks_bar)),
            ("restore_session", b(self.restore_session)),
            ("adblock", b(self.adblock)),
            ("download_dir", self.download_dir.clone()),
            ("proxy", self.proxy.clone()),
        ]
    }

    pub fn serialize(&self) -> String {
        let mut rows = vec![vec!["schema".to_string(), "1".to_string()]];
        rows.extend(
            self.pairs()
                .into_iter()
                .map(|(k, v)| vec![k.to_string(), v]),
        );
        store::encode(&rows)
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Settings::default();
        for row in store::decode(text) {
            if let [key, value] = row.as_slice() {
                s.set(key, value);
            }
        }
        s
    }

    pub fn to_json(&self) -> Json {
        Json::obj(
            self.pairs()
                .into_iter()
                .map(|(k, v)| (k, Json::Str(v)))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut s = Settings::default();
        assert!(s.set("theme", "light"));
        assert!(s.set("adblock", "0"));
        assert!(s.set("accent", "#00aaff"));
        assert_eq!(Settings::parse(&s.serialize()), s);
    }

    #[test]
    fn rejects_invalid_values() {
        let mut s = Settings::default();
        assert!(!s.set("accent", "red;}body{"));
        assert!(!s.set("theme", "pink"));
        assert!(!s.set("adblock", "yes"));
        assert!(!s.set("download_dir", "relative/path"));
        assert!(!s.set("unknown", "1"));
        for bad in [
            "host:1",
            "ftp://h:1",
            "http://h",
            "http://h:0",
            "http://h:1 --no-sandbox",
            "http://u@h:1",
        ] {
            assert!(!s.set("proxy", bad), "{bad}");
        }
        assert_eq!(s, Settings::default());
    }
}
