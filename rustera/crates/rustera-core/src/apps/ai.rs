//! Chat with any OpenAI compatible service using the user's own key.
use super::{data, fail};
use crate::controller::{Controller, Effect};
use crate::json::Json;
use crate::process::JobResult;
use crate::{util, web};

const SECRET: &[u8] = b"rustera-ai";
const CONTEXT: usize = 40;
const MAX_ATTACHMENT: usize = 5 * 1024 * 1024;

#[derive(Default)]
struct Config {
    endpoint: String,
    model: String,
    system: String,
    temperature: String,
    key: String,
}

impl Controller {
    fn ai_config(&self) -> Result<Config, String> {
        let mut c = Config {
            endpoint: "https://api.openai.com/v1".into(),
            ..Config::default()
        };
        for row in self.read_rows("ai.tsv")? {
            let [key, value] = row.as_slice() else {
                continue;
            };
            let slot = match key.as_str() {
                "endpoint" => &mut c.endpoint,
                "model" => &mut c.model,
                "system" => &mut c.system,
                "temperature" => &mut c.temperature,
                "key" => &mut c.key,
                _ => continue,
            };
            *slot = value.clone();
        }
        Ok(c)
    }

    fn ai_store(&self, c: &Config) -> Result<(), String> {
        let rows: Vec<Vec<String>> = [
            ("endpoint", &c.endpoint),
            ("model", &c.model),
            ("system", &c.system),
            ("temperature", &c.temperature),
            ("key", &c.key),
        ]
        .iter()
        .map(|(k, v)| vec![k.to_string(), v.to_string()])
        .collect();
        self.write_rows("ai.tsv", &rows)
    }

    fn ai_state(&self, draft: &str, tokens: u64) -> Result<Effect, String> {
        let c = self.ai_config()?;
        let messages = self
            .read_rows("chat.tsv")?
            .into_iter()
            .filter_map(|r| match <[String; 2]>::try_from(r) {
                Ok([role, text]) => Some(Json::obj(vec![
                    ("role", Json::Str(role)),
                    ("text", Json::Str(text)),
                ])),
                Err(_) => None,
            })
            .collect();
        Ok(data(
            "ai",
            Json::obj(vec![
                ("endpoint", Json::Str(c.endpoint)),
                ("model", Json::Str(c.model)),
                ("system", Json::Str(c.system)),
                ("temperature", Json::Str(c.temperature)),
                ("hasKey", Json::Bool(!c.key.is_empty())),
                ("busy", Json::Bool(self.apps.ai_busy)),
                ("draft", Json::str(draft)),
                ("tokens", Json::num(tokens)),
                ("messages", Json::Arr(messages)),
            ]),
        ))
    }

    pub(super) fn assistant(
        &mut self,
        name: &str,
        args: &[&str],
        fx: &mut Vec<Effect>,
    ) -> Result<(), String> {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        match name {
            "ai_config" => {
                let mut c = self.ai_config()?;
                let endpoint = arg(0).trim().trim_end_matches('/');
                // A key must never travel unencrypted over the internet.
                if !(endpoint.starts_with("https://") || web::is_local_url(endpoint)) {
                    return Err("https".into());
                }
                let temperature = arg(3).trim();
                if !temperature.is_empty()
                    && !temperature
                        .parse::<f64>()
                        .is_ok_and(|t| (0.0..=2.0).contains(&t))
                {
                    return Err("temperature".into());
                }
                // A saved key belongs to the address it was entered for.
                if util::origin(endpoint) != util::origin(&c.endpoint) {
                    c.key.clear();
                }
                c.endpoint = endpoint.into();
                c.model = arg(1).trim().into();
                c.system = arg(2).into();
                c.temperature = temperature.into();
                let key = arg(4).trim();
                if !key.is_empty() {
                    if !key.chars().all(|ch| ch.is_ascii_graphic()) {
                        return Err("key".into());
                    }
                    c.key = util::hex(&self.apps.protector.protect(key.as_bytes(), SECRET)?);
                }
                self.ai_store(&c)?;
                fx.push(data("saved", Json::str("ai")));
            }
            "ai_forget_key" => {
                let mut c = self.ai_config()?;
                c.key.clear();
                self.ai_store(&c)?;
            }
            "ai_clear" => {
                if self.apps.ai_busy {
                    return Err("busy".into());
                }
                self.write_rows("chat.tsv", &[])?;
            }
            "ai_send" => {
                if let Err(e) = self.ai_send(args, fx) {
                    // Give the typed text back.
                    fx.push(self.ai_state(arg(0), 0)?);
                    return Err(e);
                }
            }
            "ai_open" => {}
            _ => return Ok(()),
        }
        fx.push(self.ai_state("", 0)?);
        Ok(())
    }

    fn ai_send(&mut self, args: &[&str], fx: &mut Vec<Effect>) -> Result<(), String> {
        if self.apps.ai_busy {
            return Err("busy".into());
        }
        let c = self.ai_config()?;
        if c.model.is_empty() {
            return Err("model".into());
        }
        let mut text = args.first().copied().unwrap_or("").trim().to_string();
        let mut images = Vec::new();
        // Attachments follow as (kind, name, content).
        for part in args.get(1..).unwrap_or(&[]).chunks(3) {
            let [kind, file, content] = part else {
                return Err("attachment".into());
            };
            if content.len() > MAX_ATTACHMENT {
                return Err("attachment".into());
            }
            match *kind {
                "text" => text.push_str(&format!("\n\n--- {file} ---\n{content}")),
                "image" if content.starts_with("data:image/") => {
                    text.push_str(&format!("\n[{file}]"));
                    images.push(*content);
                }
                _ => return Err("attachment".into()),
            }
        }
        if text.is_empty() {
            return Err("empty".into());
        }
        let mut history = self.read_rows("chat.tsv")?;
        let mut messages = Vec::new();
        let message = |role: &str, content: Json| {
            Json::obj(vec![("role", Json::str(role)), ("content", content)])
        };
        if !c.system.is_empty() {
            messages.push(message("system", Json::str(c.system.as_str())));
        }
        for row in &history[history.len().saturating_sub(CONTEXT)..] {
            if let [role, old] = row.as_slice() {
                messages.push(message(role, Json::str(old.as_str())));
            }
        }
        let content = if images.is_empty() {
            Json::str(text.as_str())
        } else {
            let mut parts = vec![Json::obj(vec![
                ("type", Json::str("text")),
                ("text", Json::str(text.as_str())),
            ])];
            parts.extend(images.into_iter().map(|url| {
                Json::obj(vec![
                    ("type", Json::str("image_url")),
                    ("image_url", Json::obj(vec![("url", Json::str(url))])),
                ])
            }));
            Json::Arr(parts)
        };
        messages.push(message("user", content));
        let mut body = vec![
            ("model", Json::str(c.model.as_str())),
            ("messages", Json::Arr(messages)),
        ];
        if let Ok(t) = c.temperature.parse() {
            body.push(("temperature", Json::Num(t)));
        }
        let mut headers = vec!["Content-Type: application/json".to_string()];
        if !c.key.is_empty() {
            let sealed = util::unhex(&c.key).ok_or("key")?;
            let key = String::from_utf8(self.apps.protector.unprotect(&sealed, SECRET)?)
                .map_err(|_| "key")?;
            headers.push(format!("Authorization: Bearer {key}"));
        }
        let url = format!("{}/chat/completions", c.endpoint);
        let body = Json::obj(body).dump();
        let job = web::job(
            "ai",
            &web::Request {
                method: "POST",
                url: &url,
                headers,
                body: Some(&body),
            },
            &self.dir.join("ai-request.json"),
            "\n%{http_code}",
        )?;
        history.push(vec!["user".into(), text]);
        self.write_rows("chat.tsv", &history)?;
        self.apps.ai_busy = true;
        fx.push(Effect::Run(job));
        Ok(())
    }

    pub(super) fn assistant_reply(&mut self, result: &JobResult) -> Vec<Effect> {
        self.apps.ai_busy = false;
        let parsed = (|| {
            if !result.success {
                return Err(result.output.trim().to_string());
            }
            let (body, status) = result
                .output
                .trim_end()
                .rsplit_once('\n')
                .unwrap_or(("", ""));
            let json = Json::parse(body.trim());
            let reply = json.as_ref().and_then(|j| {
                j.get("choices")?
                    .at(0)?
                    .get("message")?
                    .get("content")?
                    .text()
            });
            match reply {
                Some(reply) if status == "200" => {
                    let tokens = match json
                        .as_ref()
                        .and_then(|j| j.get("usage")?.get("total_tokens"))
                    {
                        Some(Json::Num(n)) => *n as u64,
                        _ => 0,
                    };
                    Ok((reply.to_string(), tokens))
                }
                _ => {
                    let message = json
                        .as_ref()
                        .and_then(|j| j.get("error")?.get("message")?.text())
                        .map(str::to_string)
                        .unwrap_or_else(|| body.chars().take(300).collect());
                    Err(format!("HTTP {status}: {message}"))
                }
            }
        })();
        let finish = |c: &mut Controller| -> Result<Vec<Effect>, String> {
            let mut history = c.read_rows("chat.tsv")?;
            match &parsed {
                Ok((reply, tokens)) => {
                    history.push(vec!["assistant".into(), reply.clone()]);
                    c.write_rows("chat.tsv", &history)?;
                    Ok(vec![c.ai_state("", *tokens)?])
                }
                Err(error) => {
                    // The unanswered question goes back into the input field.
                    let draft = match history.last() {
                        Some(r) if r.first().is_some_and(|r| r == "user") => history
                            .pop()
                            .and_then(|r| r.into_iter().nth(1))
                            .unwrap_or_default(),
                        _ => String::new(),
                    };
                    c.write_rows("chat.tsv", &history)?;
                    Ok(vec![c.ai_state(&draft, 0)?, fail(error.clone())])
                }
            }
        };
        finish(self).unwrap_or_else(|e| vec![fail(e)])
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use crate::controller::Effect;
    use crate::process::{run, Job};
    use std::io::{Read, Write};

    fn job(fx: &[Effect]) -> Option<Job> {
        fx.iter().find_map(|e| match e {
            Effect::Run(j) => Some(j.clone()),
            _ => None,
        })
    }

    /// Answers one HTTP request and returns what it received.
    fn serve(
        status: &'static str,
        body: &'static str,
    ) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "http://127.0.0.1:{}/v1",
            listener.local_addr().unwrap().port()
        );
        let thread = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let n = s.read(&mut chunk).unwrap();
                got.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&got);
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let len: usize = head
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .map_or(0, |v| v.parse().unwrap());
                    if rest.len() >= len || n == 0 {
                        break;
                    }
                }
            }
            write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            String::from_utf8_lossy(&got).into_owned()
        });
        (url, thread)
    }

    #[test]
    fn real_request_reply_and_error() {
        let t = Temp::new("ai");
        let mut c = t.browser();
        assert!(job(&cmd(&mut c, &["ai_send", "hi"])).is_none());
        assert!(scripts(&cmd(
            &mut c,
            &["ai_config", "http://example.com/v1", "m", "", "", "k"]
        ))
        .contains("https"));
        let (url, server) = serve(
            "200 OK",
            r#"{"choices":[{"message":{"content":"Привет!"}}],"usage":{"total_tokens":7}}"#,
        );
        cmd(
            &mut c,
            &[
                "ai_config",
                &url,
                "test-model",
                "be brief",
                "0.5",
                "sk-TOPSECRET",
            ],
        );
        let profile = std::fs::read_to_string(t.0.join("profile/ai.tsv")).unwrap();
        assert!(!profile.contains("sk-TOPSECRET"));
        let request = job(&cmd(
            &mut c,
            &[
                "ai_send",
                "Скажи \"привет\"",
                "text",
                "a.txt",
                "line1\nline2",
                "image",
                "p.png",
                "data:image/png;base64,AAAA",
            ],
        ))
        .unwrap();
        assert!(job(&cmd(&mut c, &["ai_send", "again"])).is_none());
        let done = run(&request);
        let sent = server.join().unwrap();
        assert!(sent.starts_with("POST /v1/chat/completions"), "{sent}");
        assert!(sent.contains("Authorization: Bearer sk-TOPSECRET"));
        assert!(sent.contains("image_url") && sent.contains("line1\\nline2"));
        let ui = scripts(&c.job_done(done));
        assert!(
            ui.contains("Привет!") && ui.contains("\"tokens\":7"),
            "{ui}"
        );
        assert!(!t.0.join("profile/ai-request.json").exists());

        // Changing the server forgets the key; errors return the draft.
        let (url, server) = serve("401 Unauthorized", r#"{"error":{"message":"bad key"}}"#);
        cmd(&mut c, &["ai_config", &url, "test-model", "", "", ""]);
        let request = job(&cmd(&mut c, &["ai_send", "question"])).unwrap();
        let done = run(&request);
        assert!(!server.join().unwrap().contains("Authorization"));
        let ui = scripts(&c.job_done(done));
        assert!(
            ui.contains("HTTP 401: bad key") && ui.contains("\"draft\":\"question\""),
            "{ui}"
        );
    }
}
