//! Domain level blocking of advertising and tracking hosts.
//!
//! The list is handed to Chromium as host resolver rules, so every request to a
//! listed domain (and its subdomains) fails to resolve. This is not a full
//! filter list engine: there are no path or cosmetic rules.

/// Upper bound that keeps the engine command line within Windows limits.
pub const MAX_DOMAINS: usize = 300;
const MAX_ARGUMENT_BYTES: usize = 24_000;

pub const DEFAULT_DOMAINS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagservices.com",
    "adservice.google.com",
    "adnxs.com",
    "adsrvr.org",
    "adform.net",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "scorecardresearch.com",
    "quantserve.com",
    "rubiconproject.com",
    "pubmatic.com",
    "openx.net",
    "casalemedia.com",
    "amazon-adsystem.com",
    "moatads.com",
    "adsafeprotected.com",
    "hotjar.com",
    "mc.yandex.ru",
    "an.yandex.ru",
    "adfox.ru",
    "ads.adfox.ru",
    "ad.mail.ru",
    "top-fwz1.mail.ru",
    "smartadserver.com",
    "bidswitch.net",
    "mathtag.com",
    "serving-sys.com",
    "zedo.com",
    "popads.net",
    "propellerads.com",
    "mgid.com",
    "revcontent.com",
    "bluekai.com",
    "demdex.net",
];

fn valid_domain(d: &str) -> bool {
    d.len() <= 100
        && d.contains('.')
        && !d.starts_with(['.', '-'])
        && !d.ends_with(['.', '-'])
        && d.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        && d.rsplit('.')
            .next()
            .is_some_and(|t| t.chars().any(|c| c.is_ascii_alphabetic()))
}

/// Reads plain domain lists, hosts files and simple `||domain^` filter rules.
/// Anything with extra conditions is ignored rather than over-blocked.
pub fn parse_list(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(['#', '!', '[']) {
            continue;
        }
        let candidate = if let Some(rule) = line.strip_prefix("||") {
            match rule.strip_suffix('^') {
                Some(d) => d,
                None => continue,
            }
        } else {
            let mut parts = line.split('#').next().unwrap_or("").split_whitespace();
            match (parts.next(), parts.next(), parts.next()) {
                (Some("0.0.0.0" | "127.0.0.1"), Some(d), None) => d,
                (Some(d), None, None) => d,
                _ => continue,
            }
        };
        let candidate = candidate.to_ascii_lowercase();
        if valid_domain(&candidate) {
            out.push(candidate);
        }
    }
    out
}

/// Builds the engine switch. User domains come first so the cap never drops them
/// in favour of built-in ones.
pub fn resolver_argument(user_list: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut rules: Vec<String> = Vec::new();
    let mut size = 0;
    let all = parse_list(user_list)
        .into_iter()
        .chain(DEFAULT_DOMAINS.iter().map(|d| d.to_string()));
    for d in all {
        if seen.len() >= MAX_DOMAINS || !seen.insert(d.clone()) {
            continue;
        }
        let rule = format!("MAP {d} ~NOTFOUND, MAP *.{d} ~NOTFOUND");
        if size + rule.len() > MAX_ARGUMENT_BYTES {
            break;
        }
        size += rule.len() + 2;
        rules.push(rule);
    }
    format!("--host-resolver-rules=\"{}\"", rules.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_formats_only() {
        let text = "# c\n! c\nads.example.com\n0.0.0.0 track.example.org # x\n||pix.example.net^\n\
                    ||cond.example.net^$third-party\nlocalhost\n0.0.0.0 0.0.0.0\nbad\"quote.com\n";
        assert_eq!(
            parse_list(text),
            vec!["ads.example.com", "track.example.org", "pix.example.net"]
        );
    }

    #[test]
    fn argument_is_bounded() {
        let big: String = (0..2000)
            .map(|i| format!("{}{i}.example.com\n", "a".repeat(60)))
            .collect();
        let arg = resolver_argument(&big);
        assert!(arg.len() < MAX_ARGUMENT_BYTES + 100);
        assert!(resolver_argument("").contains("MAP *.doubleclick.net ~NOTFOUND"));
    }
}
