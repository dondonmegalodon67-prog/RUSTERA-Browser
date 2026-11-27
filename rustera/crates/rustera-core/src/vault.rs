//! Password vault. Every record is encrypted by the operating system (DPAPI on
//! Windows) with the master password as additional secret. No own cryptography.
use std::path::{Path, PathBuf};

use crate::{store, util};

/// Operating system data protection.
pub trait Protector {
    fn protect(&self, data: &[u8], secret: &[u8]) -> Result<Vec<u8>, String>;
    fn unprotect(&self, data: &[u8], secret: &[u8]) -> Result<Vec<u8>, String>;
}

pub struct Unavailable;
impl Protector for Unavailable {
    fn protect(&self, _: &[u8], _: &[u8]) -> Result<Vec<u8>, String> {
        Err("unavailable".into())
    }
    fn unprotect(&self, _: &[u8], _: &[u8]) -> Result<Vec<u8>, String> {
        Err("unavailable".into())
    }
}

pub const IDLE_LOCK_SECS: u64 = 300;
const CHECK: &[u8] = b"rustera-vault-1";

#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub url: String,
    pub user: String,
    pub password: String,
}

#[derive(Default)]
pub struct Vault {
    path: PathBuf,
    check: Vec<u8>,
    records: Vec<Vec<u8>>,
    master: Option<String>,
    entries: Vec<Login>,
    last_use: u64,
}

fn pack(l: &Login) -> Vec<u8> {
    store::encode(&[vec![l.url.clone(), l.user.clone(), l.password.clone()]]).into_bytes()
}

fn unpack(bytes: Vec<u8>) -> Option<Login> {
    let row = store::decode(&String::from_utf8(bytes).ok()?)
        .into_iter()
        .next()?;
    let [url, user, password] = <[String; 3]>::try_from(row).ok()?;
    Some(Login {
        url,
        user,
        password,
    })
}

impl Vault {
    pub fn load(path: &Path) -> std::io::Result<Vault> {
        let mut v = Vault {
            path: path.to_path_buf(),
            ..Vault::default()
        };
        for row in store::decode(&store::read_optional(path)?) {
            match row.as_slice() {
                [kind, data] if kind == "check" => v.check = util::unhex(data).unwrap_or_default(),
                [kind, data] if kind == "item" => v.records.extend(util::unhex(data)),
                _ => {}
            }
        }
        Ok(v)
    }

    pub fn exists(&self) -> bool {
        !self.check.is_empty()
    }
    pub fn unlocked(&self) -> bool {
        self.master.is_some()
    }
    pub fn entries(&self) -> &[Login] {
        &self.entries
    }

    pub fn create(&mut self, p: &dyn Protector, master: &str, now: u64) -> Result<(), String> {
        if self.exists() {
            return Err("exists".into());
        }
        if master.chars().count() < 8 {
            return Err("short".into());
        }
        self.check = p.protect(CHECK, master.as_bytes())?;
        if let Err(e) = self.write(&[]) {
            self.check.clear();
            return Err(e);
        }
        self.master = Some(master.into());
        self.last_use = now;
        Ok(())
    }

    /// True when `master` opens this vault. Used for re-authentication.
    pub fn verify(&self, p: &dyn Protector, master: &str) -> bool {
        self.exists()
            && p.unprotect(&self.check, master.as_bytes())
                .is_ok_and(|d| d == CHECK)
    }

    pub fn unlock(&mut self, p: &dyn Protector, master: &str, now: u64) -> Result<(), String> {
        if !self.verify(p, master) {
            return Err("wrong".into());
        }
        let mut entries = Vec::with_capacity(self.records.len());
        for r in &self.records {
            // Failing loudly beats silently dropping a password on next save.
            let plain = p.unprotect(r, master.as_bytes())?;
            entries.push(unpack(plain).ok_or("damaged")?);
        }
        self.entries = entries;
        self.master = Some(master.into());
        self.last_use = now;
        Ok(())
    }

    pub fn lock(&mut self) {
        self.master = None;
        self.entries.clear();
    }

    pub fn touch(&mut self, now: u64) {
        self.last_use = now;
    }

    /// Locks after inactivity. Returns true when it just locked.
    pub fn expire(&mut self, now: u64) -> bool {
        let expired = self.unlocked() && now.saturating_sub(self.last_use) >= IDLE_LOCK_SECS;
        if expired {
            self.lock();
        }
        expired
    }

    fn write(&self, records: &[Vec<u8>]) -> Result<(), String> {
        let mut rows = vec![vec!["check".to_string(), util::hex(&self.check)]];
        rows.extend(
            records
                .iter()
                .map(|r| vec!["item".to_string(), util::hex(r)]),
        );
        store::write_atomic(&self.path, &store::encode(&rows)).map_err(|e| e.to_string())
    }

    /// Replaces all entries; memory changes only after the file is saved.
    fn replace(&mut self, p: &dyn Protector, entries: Vec<Login>) -> Result<(), String> {
        let master = self.master.as_ref().ok_or("locked")?;
        let records = entries
            .iter()
            .map(|e| p.protect(&pack(e), master.as_bytes()))
            .collect::<Result<Vec<_>, _>>()?;
        self.write(&records)?;
        self.records = records;
        self.entries = entries;
        Ok(())
    }

    /// Adds logins, updating the password of an existing site and user.
    pub fn add(&mut self, p: &dyn Protector, logins: Vec<Login>) -> Result<usize, String> {
        let mut all = self.entries.clone();
        let mut changed = 0;
        for l in logins {
            if util::origin(&l.url).is_none() || l.password.is_empty() {
                continue;
            }
            changed += 1;
            match all.iter_mut().find(|e| e.url == l.url && e.user == l.user) {
                Some(e) => e.password = l.password,
                None => all.push(l),
            }
        }
        self.replace(p, all)?;
        Ok(changed)
    }

    pub fn remove(&mut self, p: &dyn Protector, index: usize) -> Result<(), String> {
        let mut all = self.entries.clone();
        if index >= all.len() {
            return Err("missing".into());
        }
        all.remove(index);
        self.replace(p, all)
    }

    pub fn find_for(&self, page_url: &str) -> Option<&Login> {
        let page = util::origin(page_url)?;
        self.entries
            .iter()
            .find(|e| util::origin(&e.url).as_deref() == Some(&page))
    }

    /// CSV format of Chrome and Edge. Contains plain text passwords.
    pub fn export_csv(&self) -> String {
        let mut out = util::csv_line(&["name", "url", "username", "password"]);
        for e in &self.entries {
            let name = util::origin(&e.url).unwrap_or_default();
            out.push_str(&util::csv_line(&[&name, &e.url, &e.user, &e.password]));
        }
        out
    }
}

/// Reads the password CSV exported by Chrome, Edge, Firefox and similar.
pub fn parse_logins_csv(text: &str) -> Vec<Login> {
    let rows = util::parse_csv(text);
    let Some(head) = rows.first() else {
        return Vec::new();
    };
    let column = |names: &[&str]| {
        head.iter()
            .position(|h| names.contains(&h.trim().to_ascii_lowercase().as_str()))
    };
    let (Some(url), Some(user), Some(password)) = (
        column(&["url", "login_uri"]),
        column(&["username", "login_username"]),
        column(&["password", "login_password"]),
    ) else {
        return Vec::new();
    };
    rows.iter()
        .skip(1)
        .filter_map(|r| {
            Some(Login {
                url: r.get(url)?.clone(),
                user: r.get(user)?.clone(),
                password: r.get(password)?.clone(),
            })
        })
        .collect()
}

/// Reversible stand-in for tests only.
#[cfg(test)]
pub struct TestProtector;
#[cfg(test)]
impl Protector for TestProtector {
    fn protect(&self, data: &[u8], secret: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = vec![secret.len() as u8];
        out.extend_from_slice(secret);
        out.extend(data.iter().map(|b| b ^ 0x5a));
        Ok(out)
    }
    fn unprotect(&self, data: &[u8], secret: &[u8]) -> Result<Vec<u8>, String> {
        let n = *data.first().ok_or("empty")? as usize;
        if data.get(1..1 + n) != Some(secret) {
            return Err("wrong".into());
        }
        Ok(data[1 + n..].iter().map(|b| b ^ 0x5a).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle() {
        let path = std::env::temp_dir().join(format!("rustera-vault-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let p = TestProtector;
        let mut v = Vault::load(&path).unwrap();
        assert_eq!(v.add(&p, vec![]), Err("locked".into()));
        assert_eq!(v.create(&p, "short", 0), Err("short".into()));
        v.create(&p, "master-123", 0).unwrap();
        let csv =
            "name,url,username,password\nx,https://a.example/login,bob,s3cr3t\n,notaurl,a,b\n";
        assert_eq!(v.add(&p, parse_logins_csv(csv)).unwrap(), 1);
        assert!(!std::fs::read_to_string(&path).unwrap().contains("s3cr3t"));
        assert!(v.expire(IDLE_LOCK_SECS));
        assert!(v.entries().is_empty());
        let mut v = Vault::load(&path).unwrap();
        assert!(v.unlock(&p, "wrong-pass", 0).is_err());
        v.unlock(&p, "master-123", 0).unwrap();
        assert_eq!(v.find_for("https://a.example/other").unwrap().user, "bob");
        assert!(v.find_for("http://a.example/").is_none());
        assert!(v.find_for("https://a.example.evil.com/").is_none());
        assert_eq!(parse_logins_csv(&v.export_csv()), v.entries());
        v.remove(&p, 0).unwrap();
        assert!(v.entries().is_empty());
        std::fs::remove_file(path).unwrap();
    }
}
