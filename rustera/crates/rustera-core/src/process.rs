//! Runs external tools without a shell, with a time limit and an output limit.
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const MAX_OUTPUT: u64 = 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Job {
    /// Tells the controller what to do with the result.
    pub tag: String,
    pub program: String,
    pub args: Vec<String>,
    /// User values reach scripts only through the environment, never as code.
    pub env: Vec<(String, String)>,
    pub stdin: String,
    pub cwd: Option<PathBuf>,
    pub timeout_secs: u64,
    /// Temporary files removed after the run.
    pub cleanup: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JobResult {
    pub tag: String,
    pub success: bool,
    pub output: String,
}

impl Job {
    pub fn new(tag: &str, program: &str, args: &[&str]) -> Job {
        Job {
            tag: tag.into(),
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            timeout_secs: 60,
            ..Job::default()
        }
    }

    /// A fixed PowerShell script. Encoding it avoids every quoting problem.
    pub fn powershell(tag: &str, script: &str) -> Job {
        let full = format!(
            "$ProgressPreference='SilentlyContinue';\
             [Console]::OutputEncoding=[Text.Encoding]::UTF8;{script}"
        );
        Job::new(
            tag,
            "powershell.exe",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &encode_script(&full),
            ],
        )
    }

    pub fn env(mut self, key: &str, value: &str) -> Job {
        self.env.push((key.into(), value.into()));
        self
    }
}

pub fn encode_script(script: &str) -> String {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    crate::util::base64(&utf16)
}

#[cfg(windows)]
pub fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}
#[cfg(not(windows))]
pub fn hide_window(_: &mut Command) {}

/// Console tools write in the system code page, not necessarily UTF-8.
pub fn decode_output(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => decode_oem(e.as_bytes()),
    }
}

#[cfg(windows)]
fn decode_oem(bytes: &[u8]) -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(
            page: u32,
            flags: u32,
            src: *const u8,
            src_len: i32,
            dst: *mut u16,
            dst_len: i32,
        ) -> i32;
    }
    const OEM: u32 = 1;
    let Ok(len) = i32::try_from(bytes.len()) else {
        return String::new();
    };
    // One input byte never produces more than one UTF-16 unit.
    let mut wide = vec![0u16; bytes.len()];
    // SAFETY: pointers and lengths describe the two live buffers.
    let n = unsafe { MultiByteToWideChar(OEM, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    String::from_utf16_lossy(&wide[..n.max(0) as usize])
}
#[cfg(not(windows))]
fn decode_oem(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn drain(source: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut source) = source {
            let _ = (&mut source).take(MAX_OUTPUT).read_to_end(&mut kept);
            // Keep reading so the child never blocks on a full pipe.
            let _ = std::io::copy(&mut source, &mut std::io::sink());
        }
        let _ = tx.send(kept);
    });
    rx
}

pub fn run(job: &Job) -> JobResult {
    let result = execute(job);
    for path in &job.cleanup {
        let _ = std::fs::remove_file(path);
    }
    let (success, output) = match result {
        Ok(done) => done,
        Err(e) => (false, format!("{}: {e}", job.program)),
    };
    JobResult {
        tag: job.tag.clone(),
        success,
        output,
    }
}

fn execute(job: &Job) -> std::io::Result<(bool, String)> {
    let mut command = Command::new(&job.program);
    command
        .args(&job.args)
        .envs(job.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = &job.cwd {
        command.current_dir(dir);
    }
    hide_window(&mut command);
    let mut child = command.spawn()?;
    if let Some(mut pipe) = child.stdin.take() {
        let input = job.stdin.clone();
        std::thread::spawn(move || {
            let _ = pipe.write_all(input.as_bytes());
        });
    }
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let limit = Instant::now() + Duration::from_secs(job.timeout_secs.max(1));
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if Instant::now() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // A grandchild may keep a pipe open, so waiting here is bounded too.
    let wait = Duration::from_secs(2);
    let mut text = decode_output(out.recv_timeout(wait).unwrap_or_default());
    let errors = decode_output(err.recv_timeout(wait).unwrap_or_default());
    if !errors.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&errors);
    }
    if status.is_none() {
        text.push_str("\n[timeout]");
    }
    Ok((status.is_some_and(|s| s.success()), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_encoding_is_utf16() {
        assert_eq!(encode_script("ab"), "YQBiAA==");
    }

    #[cfg(unix)]
    #[test]
    fn runs_limits_and_cleans() {
        let file = std::env::temp_dir().join(format!("rustera-job-{}", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let mut job = Job::new("t", "sh", &["-c", "cat; echo \"$V\"; echo bad >&2; exit 3"])
            .env("V", "$(id)");
        job.stdin = "in\n".into();
        job.cleanup.push(file.clone());
        let r = run(&job);
        assert!(!r.success);
        assert_eq!(r.output, "in\n$(id)\n\nbad\n");
        assert!(!file.exists());
        let mut slow = Job::new("t", "sleep", &["30"]);
        slow.timeout_secs = 1;
        assert!(run(&slow).output.contains("[timeout]"));
        assert!(!run(&Job::new("t", "no-such-program-x", &[])).success);
    }
}
