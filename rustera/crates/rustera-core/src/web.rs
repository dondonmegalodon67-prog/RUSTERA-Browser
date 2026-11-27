//! HTTP requests through the `curl` program that ships with Windows. Secrets are
//! passed on standard input, never on the command line.
use std::path::Path;

use crate::process::Job;

fn quote(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}

pub fn is_local_url(url: &str) -> bool {
    crate::util::origin(url).is_some_and(|o| {
        let host = o.split("://").nth(1).unwrap_or("");
        let host = if host.starts_with('[') {
            host.split(']').next().unwrap_or("").trim_start_matches('[')
        } else {
            host.split(':').next().unwrap_or("")
        };
        host == "localhost"
            || host == "::1"
            || host.parse::<std::net::IpAddr>().is_ok_and(|ip| match ip {
                std::net::IpAddr::V4(v) => v.is_loopback() || v.is_private(),
                std::net::IpAddr::V6(v) => v.is_loopback(),
            })
    })
}

pub struct Request<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub headers: Vec<String>,
    pub body: Option<&'a str>,
}

/// Builds the job. A body is written to `body_file`, removed after the run.
pub fn job(tag: &str, r: &Request, body_file: &Path, format: &str) -> Result<Job, String> {
    if crate::util::origin(r.url).is_none() || r.url.chars().any(char::is_control) {
        return Err("url".into());
    }
    if r.method.is_empty() || !r.method.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err("method".into());
    }
    let mut config = vec![
        format!("url = {}", quote(r.url)),
        format!("request = {}", quote(r.method)),
        "globoff".to_string(),
        "proto = \"=http,https\"".to_string(),
        "max-filesize = 5000000".to_string(),
        format!("write-out = {}", quote(format)),
    ];
    for h in &r.headers {
        // A leading @ would make curl read headers from a file.
        let ok = h.contains(':') && !h.starts_with(['@', ':']) && !h.chars().any(char::is_control);
        if !ok {
            return Err("header".into());
        }
        config.push(format!("header = {}", quote(h)));
    }
    let mut job = Job::new(tag, "curl", &["-q", "-sS", "--max-time", "120", "-K", "-"]);
    if r.method == "HEAD" {
        config.push("head".to_string());
    }
    if let Some(body) = r.body {
        std::fs::write(body_file, body).map_err(|e| e.to_string())?;
        job.cleanup.push(body_file.to_path_buf());
        config.push(format!(
            "data-binary = {}",
            quote(&format!("@{}", body_file.display()))
        ));
    }
    job.stdin = config.join("\n") + "\n";
    job.timeout_secs = 130;
    Ok(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_addresses() {
        for u in [
            "http://localhost:11434/v1",
            "http://127.0.0.1",
            "http://192.168.1.5:8123",
            "http://[::1]:80/",
        ] {
            assert!(is_local_url(u), "{u}");
        }
        for u in [
            "http://example.com",
            "http://localhost.evil.com",
            "http://8.8.8.8",
        ] {
            assert!(!is_local_url(u), "{u}");
        }
    }

    #[test]
    fn validates_and_hides_secrets() {
        let file = std::env::temp_dir().join("rustera-web-unused");
        let mut r = Request {
            method: "GET",
            url: "https://a.example",
            headers: vec!["Authorization: Bearer TOPSECRET".into()],
            body: None,
        };
        let j = job("t", &r, &file, "").unwrap();
        assert!(!j.args.join(" ").contains("TOPSECRET"));
        assert!(j.stdin.contains("TOPSECRET"));
        for bad in ["@file", "no-colon", "A: b\nC: d"] {
            r.headers = vec![bad.into()];
            assert!(job("t", &r, &file, "").is_err(), "{bad}");
        }
        r.headers.clear();
        r.url = "file:///etc/passwd";
        assert!(job("t", &r, &file, "").is_err());
    }
}
