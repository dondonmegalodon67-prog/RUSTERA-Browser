//! Decides whether address bar input is a URL or a search query.

pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn looks_like_host(input: &str) -> bool {
    let authority = input.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (authority, None),
    };
    if let Some(p) = port {
        if p.parse::<u16>().is_err() {
            return false;
        }
    }
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let labels: Vec<&str> = host.trim_end_matches('.').split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    if labels.iter().all(|l| l.parse::<u32>().is_ok()) {
        return labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok());
    }
    let tld = labels[labels.len() - 1];
    tld.chars().count() >= 2
        && (tld.chars().all(char::is_alphabetic) || tld.starts_with("xn--"))
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        })
}

fn is_local(input: &str) -> bool {
    let host = input.split(['/', ':', '?', '#']).next().unwrap_or("");
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::Ipv4Addr>()
            .is_ok_and(|ip| ip.is_loopback() || ip.is_private())
}

/// A web site address typed by the user; search words and other schemes are refused.
pub fn site(input: &str) -> Option<String> {
    let input = input.trim();
    if input.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lower = input.to_ascii_lowercase();
    if let Some(rest) = ["http://", "https://"]
        .iter()
        .find_map(|s| lower.strip_prefix(s))
    {
        return (!rest.is_empty() && !rest.starts_with('/')).then(|| input.to_string());
    }
    if input.contains("://") || !looks_like_host(input) {
        return None;
    }
    resolve(input, "")
}

/// A keyword followed by a space searches one particular site.
pub const SHORTCUTS: &[(&str, &str)] = &[
    ("g", "https://www.google.com/search?q=%s"),
    ("ya", "https://yandex.ru/search/?text=%s"),
    ("ddg", "https://duckduckgo.com/?q=%s"),
    ("yt", "https://www.youtube.com/results?search_query=%s"),
    ("gh", "https://github.com/search?q=%s"),
    ("w", "https://ru.wikipedia.org/w/index.php?search=%s"),
    ("crate", "https://crates.io/search?q=%s"),
    ("map", "https://www.openstreetmap.org/search?query=%s"),
];

/// Turns user input into a URL. Script URLs are never executed: they are searched.
pub fn resolve(input: &str, search_template: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    let lower = input.to_ascii_lowercase();
    if ["http://", "https://", "file://", "rustera://"]
        .iter()
        .any(|s| lower.starts_with(s))
        || lower == "about:blank"
    {
        return Some(input.to_string());
    }
    if !input.contains(char::is_whitespace) && looks_like_host(input) {
        let scheme = if is_local(input) { "http" } else { "https" };
        return Some(format!("{scheme}://{input}"));
    }
    let (template, query) = input
        .split_once(' ')
        .and_then(|(word, rest)| {
            let found = SHORTCUTS.iter().find(|s| s.0 == word)?;
            Some((found.1, rest.trim_start()))
        })
        .unwrap_or((search_template, input));
    Some(template.replace("%s", &percent_encode(query)))
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: &str = "https://s.example/?q=%s";

    fn r(i: &str) -> String {
        resolve(i, S).unwrap()
    }

    #[test]
    fn urls() {
        assert_eq!(r("example.com"), "https://example.com");
        assert_eq!(r("  http://a.b/c  "), "http://a.b/c");
        assert_eq!(r("localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(r("192.168.1.1"), "http://192.168.1.1");
        assert_eq!(r("8.8.8.8"), "https://8.8.8.8");
        assert_eq!(r("сайт.рф"), "https://сайт.рф");
        assert_eq!(r("rustera://settings"), "rustera://settings");
    }

    #[test]
    fn shortcuts() {
        assert_eq!(
            r("yt rust lang"),
            "https://www.youtube.com/results?search_query=rust+lang"
        );
        assert_eq!(r("yt"), "https://s.example/?q=yt");
        assert_eq!(r("ytx rust"), "https://s.example/?q=ytx+rust");
    }

    #[test]
    fn searches() {
        assert_eq!(r("rust language"), "https://s.example/?q=rust+language");
        assert_eq!(r("3.14"), "https://s.example/?q=3.14");
        assert_eq!(
            r("javascript:alert(1)"),
            "https://s.example/?q=javascript%3Aalert%281%29"
        );
        assert_eq!(
            r("user@example.com"),
            "https://s.example/?q=user%40example.com"
        );
        assert_eq!(r("кот"), "https://s.example/?q=%D0%BA%D0%BE%D1%82");
        assert!(resolve("   ", S).is_none());
    }
}
