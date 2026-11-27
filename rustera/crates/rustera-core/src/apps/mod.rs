//! Tool pages: commands from the interface beyond ordinary browsing.
mod ai;
mod files;
mod library;
mod passwords;
mod remote;

use std::path::Path;

use crate::controller::{Controller, Effect};
use crate::json::Json;
use crate::process::JobResult;
use crate::vault::{Protector, Unavailable, Vault};
use crate::{store, tools};

pub(crate) struct Apps {
    pub(crate) protector: Box<dyn Protector>,
    pub(crate) vault: Vault,
    pub(crate) ai_busy: bool,
}

impl Apps {
    pub(crate) fn load(dir: &Path) -> std::io::Result<Apps> {
        Ok(Apps {
            protector: Box::new(Unavailable),
            vault: Vault::load(&dir.join("vault.tsv"))?,
            ai_busy: false,
        })
    }
}

/// Sends data for one tool page to the interface.
pub(crate) fn data(kind: &str, value: Json) -> Effect {
    Effect::Ui(format!(
        "window.rustera&&window.rustera.data({},{})",
        Json::str(kind).dump(),
        value.dump()
    ))
}

pub(crate) fn fail(code: impl Into<String>) -> Effect {
    Effect::Ui(format!(
        "window.rustera&&window.rustera.error({})",
        Json::str(code).dump()
    ))
}

pub(crate) fn output(panel: &str, ok: bool, text: &str) -> Effect {
    data(
        "output",
        Json::obj(vec![
            ("panel", Json::str(panel)),
            ("ok", Json::Bool(ok)),
            ("text", Json::str(text)),
        ]),
    )
}

impl Controller {
    /// The platform supplies encryption for secrets.
    pub fn set_protector(&mut self, protector: Box<dyn Protector>) {
        self.apps.protector = protector;
    }

    pub(crate) fn read_rows(&self, file: &str) -> Result<Vec<Vec<String>>, String> {
        store::read_optional(&self.dir.join(file))
            .map(|t| store::decode(&t))
            .map_err(|e| e.to_string())
    }

    pub(crate) fn write_rows(&self, file: &str, rows: &[Vec<String>]) -> Result<(), String> {
        store::write_atomic(&self.dir.join(file), &store::encode(rows)).map_err(|e| e.to_string())
    }

    pub(crate) fn app_command(&mut self, name: &str, args: &[&str], now: u64) -> Vec<Effect> {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        let mut fx = Vec::new();
        let result: Result<(), String> = match name {
            "tool" => tools::build(arg(0), args.get(1..).unwrap_or(&[])).map(|job| {
                fx.push(Effect::Run(job));
            }),
            "system_tool" => match tools::system_tool(arg(0)) {
                Some((program, list)) => {
                    fx.push(Effect::Launch {
                        program,
                        args: list,
                    });
                    Ok(())
                }
                None => Err("unknown".into()),
            },
            "serial_open" => arg(1)
                .parse()
                .ok()
                .and_then(|baud| crate::serial::job(arg(0), baud))
                .map(|job| fx.push(Effect::SerialOpen(job)))
                .ok_or_else(|| "port".into()),
            "serial_send" => {
                fx.push(Effect::SerialSend(arg(0).to_string()));
                Ok(())
            }
            "serial_close" => {
                fx.push(Effect::SerialClose);
                Ok(())
            }
            n if n.starts_with("vault_") => self.passwords(n, args, now, &mut fx),
            n if n.starts_with("ai_") => self.assistant(n, args, &mut fx),
            n if n.starts_with("fs_") || n.starts_with("studio_") => self.files(n, args, &mut fx),
            n if ["note_", "task_", "ws_", "backup_", "project_", "privacy_"]
                .iter()
                .any(|p| n.starts_with(p)) =>
            {
                self.library(n, args, now, &mut fx)
            }
            n if ["ssh_", "api_", "ha_"].iter().any(|p| n.starts_with(p)) => {
                self.remote(n, args, &mut fx)
            }
            _ => Ok(()),
        };
        if let Err(code) = result {
            // A failed tool request must not leave its panel waiting.
            if name == "tool" {
                fx.push(output(arg(0).split('.').next().unwrap_or(""), false, &code));
            } else if name == "api_send" {
                fx.push(output("api", false, &code));
            }
            fx.push(fail(code));
        }
        fx
    }

    /// Result of an external program started for a tool page.
    pub fn job_done(&mut self, result: JobResult) -> Vec<Effect> {
        match result.tag.as_str() {
            "ai" => self.assistant_reply(&result),
            "ha_states" => vec![self.home_states(&result)],
            tag => match tag.strip_prefix("out:") {
                Some(panel) => vec![output(panel, result.success, &result.output)],
                None => Vec::new(),
            },
        }
    }

    /// Periodic work: the vault locks itself after inactivity.
    pub fn tick(&mut self, now: u64) -> Vec<Effect> {
        if self.apps.vault.expire(now) {
            vec![self.vault_state()]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::path::PathBuf;

    pub struct Temp(pub PathBuf);
    impl Temp {
        pub fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("rustera-app-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Temp(p)
        }
        pub fn browser(&self) -> Controller {
            let mut c = Controller::load(&self.0.join("profile")).unwrap();
            c.set_protector(Box::new(crate::vault::TestProtector));
            c
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    pub fn cmd(c: &mut Controller, parts: &[&str]) -> Vec<Effect> {
        c.command(&parts.join(&crate::controller::SEP.to_string()), 1000)
    }
    pub fn scripts(fx: &[Effect]) -> String {
        fx.iter()
            .filter_map(|e| match e {
                Effect::Ui(s) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    }
}
