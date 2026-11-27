//! Notes, tasks, workspaces and local backups.
use std::path::{Path, PathBuf};

use super::data;
use crate::controller::{Controller, Effect};
use crate::json::Json;

const BACKUP_FILES: &[&str] = &[
    "settings.tsv",
    "history.tsv",
    "bookmarks.tsv",
    "downloads.tsv",
    "notes.tsv",
    "tasks.tsv",
    "workspaces.tsv",
    "ssh.tsv",
    "api.tsv",
    "api_vars.tsv",
    "ai.tsv",
    "chat.tsv",
    "ha.tsv",
    "vault.tsv",
    "wallpaper.txt",
    "blocklist.txt",
    "studio.tsv",
    "quick.tsv",
    "projects.tsv",
];
const MARKER: &str = "rustera-backup.txt";

fn io(e: std::io::Error) -> String {
    e.to_string()
}

fn strings(row: &[String]) -> Json {
    Json::Arr(row.iter().map(|s| Json::str(s.as_str())).collect())
}

impl Controller {
    fn table(&self, kind: &str, file: &str) -> Result<Effect, String> {
        let rows = self.read_rows(file)?;
        Ok(data(
            kind,
            Json::Arr(rows.iter().map(|r| strings(r)).collect()),
        ))
    }

    pub(super) fn library(
        &mut self,
        name: &str,
        args: &[&str],
        now: u64,
        fx: &mut Vec<Effect>,
    ) -> Result<(), String> {
        let arg = |i: usize| args.get(i).copied().unwrap_or("");
        let index = arg(0).parse::<usize>().ok();
        match name {
            // Notes are [title, body]; an empty index creates a new one.
            "note_save" => {
                let mut rows = self.read_rows("notes.tsv")?;
                let row = vec![arg(1).to_string(), arg(2).to_string()];
                match index {
                    Some(i) => *rows.get_mut(i).ok_or("missing")? = row,
                    None => rows.push(row),
                }
                self.write_rows("notes.tsv", &rows)?;
                fx.push(self.table("notes", "notes.tsv")?);
            }
            "note_delete" | "task_delete" => {
                let (kind, file) = if name == "note_delete" {
                    ("notes", "notes.tsv")
                } else {
                    ("tasks", "tasks.tsv")
                };
                let mut rows = self.read_rows(file)?;
                let i = index.filter(|i| *i < rows.len()).ok_or("missing")?;
                rows.remove(i);
                self.write_rows(file, &rows)?;
                fx.push(self.table(kind, file)?);
            }
            // Tasks are [done, text].
            "task_add" | "task_toggle" => {
                let mut rows = self.read_rows("tasks.tsv")?;
                if name == "task_add" {
                    if arg(0).trim().is_empty() {
                        return Err("empty".into());
                    }
                    rows.push(vec!["0".into(), arg(0).trim().into()]);
                } else {
                    let row = index.and_then(|i| rows.get_mut(i)).ok_or("missing")?;
                    let done = row.first_mut().ok_or("missing")?;
                    *done = if done == "1" { "0".into() } else { "1".into() };
                }
                self.write_rows("tasks.tsv", &rows)?;
                fx.push(self.table("tasks", "tasks.tsv")?);
            }
            "note_open" => fx.push(self.table("notes", "notes.tsv")?),
            "task_open" => fx.push(self.table("tasks", "tasks.tsv")?),
            // Workspaces are [name, url, url, ...]; private tabs are left out.
            "ws_save" => {
                let title = arg(0).trim();
                let urls: Vec<String> = self
                    .tabs
                    .all()
                    .iter()
                    .filter(|t| !t.private && !t.is_internal())
                    .map(|t| t.url.clone())
                    .collect();
                if title.is_empty() || urls.is_empty() {
                    return Err("empty".into());
                }
                let mut rows = self.read_rows("workspaces.tsv")?;
                rows.retain(|r| r.first().is_none_or(|n| n != title));
                rows.push(std::iter::once(title.to_string()).chain(urls).collect());
                self.write_rows("workspaces.tsv", &rows)?;
                fx.push(self.table("workspaces", "workspaces.tsv")?);
            }
            "ws_open" => {
                let rows = self.read_rows("workspaces.tsv")?;
                let row = index.and_then(|i| rows.get(i)).ok_or("missing")?;
                for url in row.iter().skip(1) {
                    // Added without loading; each loads when first selected.
                    self.tabs.open(url, false);
                }
                self.overlay = false;
                self.show_active(fx);
                fx.push(self.render());
            }
            "ws_delete" => {
                let mut rows = self.read_rows("workspaces.tsv")?;
                let i = index.filter(|i| *i < rows.len()).ok_or("missing")?;
                rows.remove(i);
                self.write_rows("workspaces.tsv", &rows)?;
                fx.push(self.table("workspaces", "workspaces.tsv")?);
            }
            "ws_list" => fx.push(self.table("workspaces", "workspaces.tsv")?),
            // Projects are [name, folder].
            "project_add" => {
                let path = folder(arg(1))?;
                let title = match arg(0).trim() {
                    "" => path
                        .file_name()
                        .map_or_else(|| arg(1).to_string(), |n| n.to_string_lossy().into_owned()),
                    t => t.to_string(),
                };
                let path = path.to_string_lossy().into_owned();
                let mut rows = self.read_rows("projects.tsv")?;
                rows.retain(|r| r.get(1) != Some(&path));
                rows.push(vec![title, path]);
                self.write_rows("projects.tsv", &rows)?;
                fx.push(self.table("projects", "projects.tsv")?);
            }
            "project_open" => {
                let rows = self.read_rows("projects.tsv")?;
                let row = index.and_then(|i| rows.get(i)).ok_or("missing")?;
                let path = folder(row.get(1).ok_or("missing")?)?;
                self.write_rows("studio.tsv", &[vec![path.to_string_lossy().into_owned()]])?;
                self.open_page("studio", fx);
                fx.push(self.render());
            }
            "project_delete" => {
                let mut rows = self.read_rows("projects.tsv")?;
                let i = index.filter(|i| *i < rows.len()).ok_or("missing")?;
                rows.remove(i);
                self.write_rows("projects.tsv", &rows)?;
                fx.push(self.table("projects", "projects.tsv")?);
            }
            "project_list" => fx.push(self.table("projects", "projects.tsv")?),
            // Facts for the privacy page; no secrets are included.
            "privacy_open" => {
                let ai: std::collections::HashMap<String, String> = self
                    .read_rows("ai.tsv")?
                    .into_iter()
                    .filter_map(|r| <[String; 2]>::try_from(r).ok().map(|[k, v]| (k, v)))
                    .collect();
                let ai = match ai.get("model") {
                    Some(m) if !m.is_empty() => ai.get("endpoint").cloned().unwrap_or_default(),
                    _ => String::new(),
                };
                fx.push(data(
                    "privacy",
                    Json::obj(vec![
                        ("history", Json::num(self.history.entries().len() as u64)),
                        ("downloads", Json::num(self.downloads.items().len() as u64)),
                        ("adblock", Json::Bool(self.settings.adblock)),
                        ("restore", Json::Bool(self.settings.restore_session)),
                        ("proxy", Json::str(self.settings.proxy.as_str())),
                        ("search", Json::str(self.settings.search_engine.as_str())),
                        ("restart", Json::Bool(self.restart_needed)),
                        ("ai", Json::str(ai)),
                    ]),
                ));
            }
            "backup_create" => {
                self.save().map_err(io)?;
                let base = folder(arg(0))?;
                let target = base.join(format!("rustera-backup-{now}"));
                std::fs::create_dir(&target).map_err(io)?;
                for file in BACKUP_FILES {
                    let from = self.dir.join(file);
                    if from.is_file() {
                        std::fs::copy(from, target.join(file)).map_err(io)?;
                    }
                }
                std::fs::write(target.join(MARKER), "RUSTERA Browser backup 1\n").map_err(io)?;
                fx.push(data("backup", Json::str(target.to_string_lossy())));
            }
            "backup_restore" => {
                self.restore(&folder(arg(0))?)?;
                fx.push(Effect::Layout);
                fx.push(Effect::Ui(format!(
                    "window.rustera&&window.rustera.wallpaper({})",
                    Json::str(self.wallpaper.as_str()).dump()
                )));
                fx.push(self.render());
                fx.push(data("restored", Json::Bool(true)));
            }
            _ => {}
        }
        Ok(())
    }

    /// Replaces the saved data with a backup. Open tabs stay.
    fn restore(&mut self, source: &Path) -> Result<(), String> {
        if !source.join(MARKER).is_file() {
            return Err("backup".into());
        }
        self.save().map_err(io)?;
        for file in BACKUP_FILES {
            let from = source.join(file);
            if from.is_file() {
                let to = self.dir.join(file);
                let tmp = to.with_extension("restore");
                std::fs::copy(from, &tmp).map_err(io)?;
                std::fs::rename(tmp, to).map_err(io)?;
            }
        }
        let fresh = Controller::load(&self.dir).map_err(io)?;
        self.settings = fresh.settings;
        self.history = fresh.history;
        self.bookmarks = fresh.bookmarks;
        self.downloads = fresh.downloads;
        self.wallpaper = fresh.wallpaper;
        self.quick = fresh.quick;
        self.apps.vault = fresh.apps.vault;
        self.restart_needed = true;
        Ok(())
    }
}

fn folder(path: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(path.trim());
    (p.is_absolute() && p.is_dir())
        .then_some(p)
        .ok_or_else(|| "folder".into())
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;

    #[test]
    fn projects_and_privacy() {
        let t = Temp::new("projects");
        let mut c = t.browser();
        let dir = t.0.join("My App");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_str().unwrap();
        cmd(&mut c, &["project_add", "", path]);
        let ui = scripts(&cmd(&mut c, &["project_add", "", path]));
        assert_eq!(ui.matches("[\"My App\"").count(), 1, "{ui}");
        assert!(scripts(&cmd(&mut c, &["project_add", "x", "relative"])).contains("folder"));
        cmd(&mut c, &["project_open", "0"]);
        assert_eq!(c.tabs.active().url, "rustera://studio");
        assert!(scripts(&cmd(&mut c, &["project_delete", "0"])).contains("[]"));
        assert!(scripts(&cmd(&mut c, &["privacy_open"])).contains("\"adblock\":true"));
    }

    #[test]
    fn notes_tasks_workspaces_backup() {
        let t = Temp::new("lib");
        let mut c = t.browser();
        cmd(&mut c, &["note_save", "", "T", "line\n2"]);
        cmd(&mut c, &["note_save", "0", "T2", "body"]);
        cmd(&mut c, &["task_add", "do"]);
        assert!(scripts(&cmd(&mut c, &["task_toggle", "0"])).contains("[\"1\",\"do\"]"));
        assert!(scripts(&cmd(&mut c, &["note_delete", "9"])).contains("error"));
        cmd(&mut c, &["navigate", "a.example"]);
        cmd(&mut c, &["newprivate"]);
        cmd(&mut c, &["navigate", "secret.example"]);
        let ui = scripts(&cmd(&mut c, &["ws_save", "work"]));
        assert!(ui.contains("a.example") && !ui.contains("secret"));
        let before = c.tabs.all().len();
        cmd(&mut c, &["ws_open", "0"]);
        assert_eq!(c.tabs.all().len(), before + 1);

        cmd(&mut c, &["bookmark_toggle"]);
        cmd(&mut c, &["backup_create", t.0.to_str().unwrap()]);
        let backup = t.0.join("rustera-backup-1000");
        cmd(&mut c, &["bookmark_toggle"]);
        cmd(&mut c, &["note_delete", "0"]);
        assert!(c.bookmarks.items().is_empty());
        assert!(
            scripts(&cmd(&mut c, &["backup_restore", t.0.to_str().unwrap()])).contains("backup")
        );
        cmd(&mut c, &["backup_restore", backup.to_str().unwrap()]);
        assert_eq!(c.bookmarks.items().len(), 1);
        assert!(scripts(&cmd(&mut c, &["note_open"])).contains("T2"));
        c.save().unwrap();
        assert_eq!(t.browser().bookmarks.items().len(), 1);
    }
}
