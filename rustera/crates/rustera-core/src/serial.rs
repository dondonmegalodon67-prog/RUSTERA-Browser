//! Serial monitor: a helper process owns the port and is connected by pipes.
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};

use crate::process::{hide_window, Job};

pub const BAUD_RATES: &[u32] = &[
    1200, 2400, 4800, 9600, 19200, 38400, 57600, 74880, 115200, 230400, 460800, 921600,
];

const SCRIPT: &str = "$ErrorActionPreference='Stop';\
$p=New-Object System.IO.Ports.SerialPort $env:RUSTERA_PORT,([int]$env:RUSTERA_BAUD),'None',8,'One';\
$p.Encoding=New-Object Text.UTF8Encoding $false;$p.WriteTimeout=2000;$p.Open();\
try{$r=New-Object IO.StreamReader([Console]::OpenStandardInput()),([Text.Encoding]::UTF8);\
$line=$r.ReadLineAsync();\
while($p.IsOpen){if($p.BytesToRead -gt 0){[Console]::Out.Write($p.ReadExisting());[Console]::Out.Flush()};\
if($line.IsCompleted){if($null -eq $line.Result){break};$p.WriteLine($line.Result);$line=$r.ReadLineAsync()};\
Start-Sleep -Milliseconds 30}}finally{$p.Close()}";

pub fn valid_port(port: &str) -> bool {
    port.strip_prefix("COM")
        .is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn job(port: &str, baud: u32) -> Option<Job> {
    (valid_port(port) && BAUD_RATES.contains(&baud)).then(|| {
        Job::powershell("serial", SCRIPT)
            .env("RUSTERA_PORT", port)
            .env("RUSTERA_BAUD", &baud.to_string())
    })
}

pub struct Session {
    child: Child,
    input: ChildStdin,
}

/// Splits off the bytes of an unfinished UTF-8 character at the end.
fn take_text(buffer: &mut Vec<u8>) -> String {
    let end = match std::str::from_utf8(buffer) {
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        _ => buffer.len(),
    };
    let text = String::from_utf8_lossy(&buffer[..end]).into_owned();
    buffer.drain(..end);
    text
}

fn forward(mut source: impl Read + Send + 'static, sink: impl Fn(String) + Send + 'static) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        let mut pending = Vec::new();
        while let Ok(n) = source.read(&mut chunk) {
            if n == 0 {
                break;
            }
            pending.extend_from_slice(&chunk[..n]);
            let text = take_text(&mut pending);
            if !text.is_empty() {
                sink(text);
            }
            // Gives the interface time to keep up with a chatty device.
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    });
}

impl Session {
    pub fn open(
        job: &Job,
        sink: impl Fn(String) + Send + Clone + 'static,
    ) -> std::io::Result<Session> {
        let mut command = Command::new(&job.program);
        command
            .args(&job.args)
            .envs(job.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_window(&mut command);
        let mut child = command.spawn()?;
        let input = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        if let Some(out) = child.stdout.take() {
            forward(out, sink.clone());
        }
        if let Some(err) = child.stderr.take() {
            forward(err, sink);
        }
        Ok(Session { child, input })
    }

    pub fn send(&mut self, line: &str) -> std::io::Result<()> {
        writeln!(self.input, "{}", line.replace(['\r', '\n'], " "))?;
        self.input.flush()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_port_and_speed() {
        assert!(job("COM3", 115200).is_some());
        assert!(job("COM3", 1).is_none());
        for p in ["COM", "COM1234", "com1", "COM1;x", "\\\\.\\COM1"] {
            assert!(job(p, 9600).is_none(), "{p}");
        }
    }

    #[test]
    fn keeps_split_characters() {
        let bytes = "aж".as_bytes();
        let mut buf = bytes[..2].to_vec();
        assert_eq!(take_text(&mut buf), "a");
        buf.push(bytes[2]);
        assert_eq!(take_text(&mut buf), "ж");
        let mut bad = vec![0xff, b'x'];
        assert_eq!(take_text(&mut bad), "\u{fffd}x");
    }
}
