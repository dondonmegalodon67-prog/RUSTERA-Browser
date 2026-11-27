use super::{data, fail};
use crate::controller::{Controller, Effect};
use crate::json::Json;
use crate::util;
use crate::vault::{parse_logins_csv, Login};
use crate::web;

/// Runs inside the page. It checks the origin again, so navigating away between
/// the click and the script cannot send a password to another site.
fn fill_script(origin: &str, login: &Login) -> String {
    let s = |v: &str| Json::str(v).dump();
    format!(
        "((o,u,w)=>{{if(location.origin!==new URL(o).origin)return;\
         const p=document.querySelector('input[type=password]');if(!p)return;\
         const set=(e,v)=>{{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);\
         for(const t of ['input','change'])e.dispatchEvent(new Event(t,{{bubbles:true}}))}};\
         const all=[...(p.form||document).querySelectorAll('input')];\
         const f=all.slice(0,all.indexOf(p)).reverse().find(e=>['text','email','tel'].includes(e.type));\
         if(f&&u)set(f,u);set(p,w)}})({},{},{})",
        s(origin),
        s(&login.user),
        s(&login.password)
    )
}

impl Controller {
    /// Entry list without passwords; those are sent one at a time on request.
    pub(crate) fn vault_state(&self) -> Effect {
        let v = &self.apps.vault;
        let entries = v
            .entries()
            .iter()
            .map(|e| {
                Json::obj(vec![
                    ("url", Json::str(e.url.as_str())),
                    ("user", Json::str(e.user.as_str())),
                ])
            })
            .collect();
        data(
            "vault",
            Json::obj(vec![
                ("exists", Json::Bool(v.exists())),
                ("unlocked", Json::Bool(v.unlocked())),
                ("entries", Json::Arr(entries)),
            ]),
        )
    }

    pub(super) fn passwords(
        &mut self,
        name: &str,
        args: &[&str],
        now: u64,
        fx: &mut Vec<Effect>,
    ) -> Result<(), String> {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        let apps = &mut self.apps;
        let (vault, p) = (&mut apps.vault, apps.protector.as_ref());
        if vault.unlocked() {
            vault.touch(now);
        }
        match name {
            "vault_create" => vault.create(p, arg(0), now)?,
            "vault_unlock" => vault.unlock(p, arg(0), now)?,
            "vault_lock" => vault.lock(),
            "vault_add" => {
                let url = if arg(0).contains("://") {
                    arg(0).into()
                } else {
                    format!("https://{}", arg(0))
                };
                let login = Login {
                    url,
                    user: arg(1).into(),
                    password: arg(2).into(),
                };
                if vault.add(p, vec![login])? == 0 {
                    return Err("login".into());
                }
            }
            "vault_import" => {
                let count = vault.add(p, parse_logins_csv(arg(0)))?;
                fx.push(data("imported", Json::num(count as u64)));
            }
            "vault_remove" => vault.remove(p, arg(0).parse().map_err(|_| "missing")?)?,
            "vault_reveal" => {
                let index: usize = arg(0).parse().map_err(|_| "missing")?;
                let e = vault.entries().get(index).ok_or("locked")?;
                fx.push(data(
                    "secret",
                    Json::obj(vec![
                        ("index", Json::num(index as u64)),
                        ("password", Json::str(e.password.as_str())),
                    ]),
                ));
                return Ok(());
            }
            "vault_export" => {
                // The master password is asked again for every export.
                if !vault.unlocked() || !vault.verify(p, arg(0)) {
                    return Err("wrong".into());
                }
                fx.push(Effect::ExportFile {
                    name: "rustera-passwords.csv",
                    content: vault.export_csv(),
                });
            }
            "vault_fill" => {
                let tab = self.tabs.active().clone();
                if !vault.unlocked() {
                    self.open_page("passwords", fx);
                    fx.push(self.render());
                    fx.push(fail("locked"));
                    return Ok(());
                }
                let secure = tab.url.starts_with("https://") || web::is_local_url(&tab.url);
                let found = vault.find_for(&tab.url).filter(|_| secure && tab.has_view);
                let login = found.ok_or("nomatch")?;
                let origin = util::origin(&tab.url).ok_or("nomatch")?;
                fx.push(Effect::Eval {
                    tab: tab.id,
                    js: fill_script(&origin, login),
                });
                return Ok(());
            }
            "vault_open" => {}
            _ => return Ok(()),
        }
        fx.push(self.vault_state());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use crate::controller::{Effect, PageEvent};

    #[test]
    fn fill_export_and_lock() {
        let t = Temp::new("vault");
        let mut c = t.browser();
        cmd(&mut c, &["vault_create", "master-123"]);
        let fx = cmd(&mut c, &["vault_add", "a.example", "bob", "p\"w</script>"]);
        assert!(
            !scripts(&fx).contains("p\\\"w"),
            "list must not carry passwords"
        );
        assert!(!cmd(&mut c, &["vault_export", "bad-master"])
            .iter()
            .any(|e| matches!(e, Effect::ExportFile { .. })));
        assert!(cmd(&mut c, &["vault_export", "master-123"])
            .iter()
            .any(|e| matches!(e, Effect::ExportFile { .. })));
        cmd(&mut c, &["navigate", "https://evil.example"]);
        assert!(!cmd(&mut c, &["vault_fill"])
            .iter()
            .any(|e| matches!(e, Effect::Eval { .. })));
        cmd(&mut c, &["navigate", "https://a.example/login"]);
        let id = c.tabs.active_id();
        c.page_event(
            id,
            PageEvent::LoadFinished("https://a.example/login".into()),
            1,
        );
        let fx = c.page_command(id, "vault_fill", 1000);
        let js = fx
            .iter()
            .find_map(|e| match e {
                Effect::Eval { js, .. } => Some(js),
                _ => None,
            })
            .unwrap();
        assert!(js.contains("p\\\"w\\u003c/script"));
        // Pages may ask to fill, never to read or export.
        assert!(c.page_command(id, "vault_export", 1000).is_empty());
        assert!(!c.tick(1001).iter().any(|_| true));
        assert!(!c.tick(5000).is_empty());
        let fx = cmd(&mut c, &["vault_reveal", "0"]);
        assert!(!scripts(&fx).contains("password"));
    }
}
