//! SSH profiles, the HTTP client and Home Assistant.
use super::{data, fail, output};
use crate::controller::{Controller, Effect};
use crate::json::Json;
use crate::process::JobResult;
use crate::tools::{valid_host, valid_name};
use crate::{util, web};

const HA_SECRET: &[u8] = b"rustera-home";
const METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// Replaces `{{name}}` with values given as `name=value` lines.
fn substitute(text: &str, variables: &str) -> String {
    variables
        .lines()
        .filter_map(|l| l.split_once('='))
        .fold(text.to_string(), |t, (k, v)| {
            t.replace(&format!("{{{{{}}}}}", k.trim()), v.trim())
        })
}

impl Controller {
    fn api_state(&self) -> Result<Effect, String> {
        let saved = self
            .read_rows("api.tsv")?
            .into_iter()
            .map(|r| Json::Arr(r.into_iter().map(Json::Str).collect()))
            .collect();
        let vars = self.read_rows("api_vars.tsv")?;
        let vars = vars
            .first()
            .and_then(|r| r.first())
            .cloned()
            .unwrap_or_default();
        Ok(data(
            "api",
            Json::obj(vec![("saved", Json::Arr(saved)), ("vars", Json::Str(vars))]),
        ))
    }

    fn ssh_state(&self) -> Result<Effect, String> {
        let rows = self.read_rows("ssh.tsv")?;
        let rows = rows
            .into_iter()
            .map(|r| Json::Arr(r.into_iter().map(Json::Str).collect()));
        Ok(data("ssh", Json::Arr(rows.collect())))
    }

    fn home(&self) -> Result<(String, String), String> {
        let rows = self.read_rows("ha.tsv")?;
        match rows.first().map(Vec::as_slice) {
            Some([url, key]) => Ok((url.clone(), key.clone())),
            _ => Ok(Default::default()),
        }
    }

    fn home_state(&self) -> Result<Effect, String> {
        let (url, key) = self.home()?;
        Ok(data(
            "home",
            Json::obj(vec![
                ("url", Json::Str(url)),
                ("hasToken", Json::Bool(!key.is_empty())),
            ]),
        ))
    }

    fn home_request(
        &self,
        tag: &str,
        method: &str,
        path: &str,
        body: Option<&str>,
    ) -> Result<Effect, String> {
        let (url, key) = self.home()?;
        let sealed = util::unhex(&key).filter(|k| !k.is_empty()).ok_or("token")?;
        let token = String::from_utf8(self.apps.protector.unprotect(&sealed, HA_SECRET)?)
            .map_err(|_| "token")?;
        let url = format!("{url}{path}");
        let headers = vec![
            format!("Authorization: Bearer {token}"),
            "Content-Type: application/json".into(),
        ];
        let format = if tag == "ha_states" {
            "\n%{http_code}"
        } else {
            "\n--- HTTP %{http_code}"
        };
        web::job(
            tag,
            &web::Request {
                method,
                url: &url,
                headers,
                body,
            },
            &self.dir.join("ha-request.json"),
            format,
        )
        .map(Effect::Run)
    }

    pub(super) fn home_states(&self, result: &JobResult) -> Effect {
        let (body, status) = result
            .output
            .trim_end()
            .rsplit_once('\n')
            .unwrap_or((&result.output, ""));
        let Some(Json::Arr(list)) = Json::parse(body.trim()).filter(|_| result.success) else {
            return output(
                "home",
                false,
                &format!(
                    "HTTP {status}\n{}",
                    body.chars().take(500).collect::<String>()
                ),
            );
        };
        let entities = list
            .iter()
            .filter_map(|e| {
                let id = e.get("entity_id")?.text()?;
                let state = e.get("state")?.text()?;
                let name = e
                    .get("attributes")
                    .and_then(|a| a.get("friendly_name")?.text())
                    .unwrap_or(id);
                Some(Json::obj(vec![
                    ("id", Json::str(id)),
                    ("state", Json::str(state)),
                    ("name", Json::str(name)),
                ]))
            })
            .take(1000)
            .collect();
        data("entities", Json::Arr(entities))
    }

    pub(super) fn remote(
        &mut self,
        name: &str,
        args: &[&str],
        fx: &mut Vec<Effect>,
    ) -> Result<(), String> {
        let arg = |i: usize| args.get(i).copied().unwrap_or("").trim();
        let index = arg(0).parse::<usize>().ok();
        match name {
            // name, host, user, port
            "ssh_save" => {
                let port: u16 = arg(3).parse().ok().filter(|p| *p > 0).ok_or("port")?;
                if !valid_host(arg(1)) {
                    return Err("host".into());
                }
                if !valid_name(arg(2)) {
                    return Err("name".into());
                }
                let mut rows = self.read_rows("ssh.tsv")?;
                let title = if arg(0).is_empty() { arg(1) } else { arg(0) };
                rows.push(vec![
                    title.into(),
                    arg(1).into(),
                    arg(2).into(),
                    port.to_string(),
                ]);
                self.write_rows("ssh.tsv", &rows)?;
                fx.push(self.ssh_state()?);
            }
            "ssh_delete" => {
                let mut rows = self.read_rows("ssh.tsv")?;
                let i = index.filter(|i| *i < rows.len()).ok_or("missing")?;
                rows.remove(i);
                self.write_rows("ssh.tsv", &rows)?;
                fx.push(self.ssh_state()?);
            }
            "ssh_connect" => {
                let rows = self.read_rows("ssh.tsv")?;
                let Some([_, host, user, port]) =
                    index.and_then(|i| rows.get(i)).map(Vec::as_slice)
                else {
                    return Err("missing".into());
                };
                // The file is checked again: it may have been edited or restored.
                if !valid_host(host) || !valid_name(user) || port.parse::<u16>().is_err() {
                    return Err("host".into());
                }
                let (program, flag) = if arg(1) == "sftp" {
                    ("sftp.exe", "-P")
                } else {
                    ("ssh.exe", "-p")
                };
                fx.push(Effect::Console {
                    program,
                    args: vec![flag.into(), port.clone(), format!("{user}@{host}")],
                });
            }
            "ssh_list" => fx.push(self.ssh_state()?),
            // method, url, headers, body
            "api_send" => {
                let vars = self.read_rows("api_vars.tsv")?;
                let vars = vars
                    .first()
                    .and_then(|r| r.first())
                    .cloned()
                    .unwrap_or_default();
                let method = METHODS.iter().find(|m| **m == arg(0)).ok_or("method")?;
                let url = substitute(arg(1), &vars);
                let headers = substitute(arg(2), &vars)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .collect();
                let body = substitute(args.get(3).copied().unwrap_or(""), &vars);
                let mut job = web::job(
                    "out:api",
                    &web::Request {
                        method,
                        url: &url,
                        headers,
                        body: (!body.is_empty()).then_some(&body),
                    },
                    &self.dir.join("api-request.body"),
                    "\n--- HTTP %{http_code}, %{time_total}s",
                )?;
                // Response headers are shown above the body.
                job.stdin.push_str("include\n");
                fx.push(Effect::Run(job));
            }
            // name, method, url, headers, body
            "api_save" => {
                if arg(0).is_empty() {
                    return Err("name".into());
                }
                let mut rows = self.read_rows("api.tsv")?;
                rows.retain(|r| r.first().is_none_or(|n| n != arg(0)));
                rows.push(
                    (0..5)
                        .map(|i| args.get(i).copied().unwrap_or("").to_string())
                        .collect(),
                );
                self.write_rows("api.tsv", &rows)?;
                fx.push(self.api_state()?);
            }
            "api_delete" => {
                let mut rows = self.read_rows("api.tsv")?;
                let i = index.filter(|i| *i < rows.len()).ok_or("missing")?;
                rows.remove(i);
                self.write_rows("api.tsv", &rows)?;
                fx.push(self.api_state()?);
            }
            "api_vars" => {
                self.write_rows(
                    "api_vars.tsv",
                    &[vec![args.first().copied().unwrap_or("").into()]],
                )?;
                fx.push(self.api_state()?);
            }
            "api_open" => fx.push(self.api_state()?),
            // url, token (empty keeps the saved one)
            "ha_config" => {
                let url = arg(0).trim_end_matches('/');
                if !(url.starts_with("https://")
                    || web::is_local_url(url)
                    || url.ends_with(".local:8123"))
                {
                    return Err("https".into());
                }
                if util::origin(url).is_none() {
                    return Err("url".into());
                }
                let (old, mut key) = self.home()?;
                if util::origin(&old) != util::origin(url) {
                    key.clear();
                }
                if !arg(1).is_empty() {
                    key = util::hex(&self.apps.protector.protect(arg(1).as_bytes(), HA_SECRET)?);
                }
                self.write_rows("ha.tsv", &[vec![url.into(), key]])?;
                fx.push(self.home_state()?);
            }
            "ha_open" => fx.push(self.home_state()?),
            "ha_states" => {
                fx.push(self.home_request("ha_states", "GET", "/api/states", None)?);
            }
            // entity id, service: turn_on, turn_off or toggle
            "ha_call" => {
                let entity = arg(0);
                let service = ["turn_on", "turn_off", "toggle"]
                    .iter()
                    .find(|s| **s == arg(1))
                    .ok_or("service")?;
                if !entity
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                    || !entity.contains('.')
                {
                    return Err("name".into());
                }
                let body = Json::obj(vec![("entity_id", Json::str(entity))]).dump();
                let path = format!("/api/services/homeassistant/{service}");
                match self.home_request("out:home", "POST", &path, Some(&body)) {
                    Ok(e) => fx.push(e),
                    Err(e) => fx.push(fail(e)),
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::process::JobResult;

    #[test]
    fn ssh_profiles() {
        let t = Temp::new("ssh");
        let mut c = t.browser();
        cmd(&mut c, &["ssh_save", "x", "-oProxyCommand=calc", "u", "22"]);
        cmd(&mut c, &["ssh_save", "x", "host", "-u", "22"]);
        cmd(&mut c, &["ssh_save", "", "host.example", "root", "2222"]);
        let fx = cmd(&mut c, &["ssh_connect", "0", "ssh"]);
        assert!(fx.contains(&Effect::Console {
            program: "ssh.exe",
            args: vec!["-p".into(), "2222".into(), "root@host.example".into()]
        }));
        assert!(!cmd(&mut c, &["ssh_connect", "1"])
            .iter()
            .any(|e| matches!(e, Effect::Console { .. })));
    }

    #[test]
    fn api_and_home() {
        let t = Temp::new("api");
        let mut c = t.browser();
        assert_eq!(
            substitute("{{ a }}{{a}}/{{b}}", "a = 1\nb=x=y"),
            "{{ a }}1/x=y"
        );
        cmd(&mut c, &["api_vars", "host=api.example"]);
        let fx = cmd(
            &mut c,
            &["api_send", "GET", "https://{{host}}/v", "X-A: 1\n\n", ""],
        );
        let job = fx
            .iter()
            .find_map(|e| match e {
                Effect::Run(j) => Some(j),
                _ => None,
            })
            .unwrap();
        assert!(job.stdin.contains("https://api.example/v") && job.cleanup.is_empty());
        cmd(&mut c, &["ha_config", "http://192.168.1.2:8123", "TOKEN"]);
        assert!(!std::fs::read_to_string(t.0.join("profile/ha.tsv"))
            .unwrap()
            .contains("TOKEN"));
        assert!(cmd(&mut c, &["ha_states"])
            .iter()
            .any(|e| matches!(e, Effect::Run(_))));
        let reply = JobResult { tag: "ha_states".into(), success: true, output: "[{\"entity_id\":\"light.a\",\"state\":\"on\",\"attributes\":{\"friendly_name\":\"Лампа\"}}]\n200".into() };
        assert!(scripts(&c.job_done(reply)).contains("Лампа"));
        // Moving to another server forgets the token.
        cmd(&mut c, &["ha_config", "https://other.example", ""]);
        assert!(!cmd(&mut c, &["ha_states"])
            .iter()
            .any(|e| matches!(e, Effect::Run(_))));
    }
}
