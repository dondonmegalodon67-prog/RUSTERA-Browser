//! Commands for the network, system, device, Git, Docker, VPN, archive,
//! database and terminal tools. Everything here only builds a `Job`.
use std::path::{Path, PathBuf};

use crate::process::Job;

/// A host name or address that cannot be mistaken for an option.
pub fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && !host.starts_with(['-', '/'])
        && host
            .chars()
            .all(|c| c.is_alphanumeric() || ".-_:".contains(c))
}

/// Names of containers, branches, tunnels and users.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with(['-', '/'])
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "._-/".contains(c))
}

fn folder(path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path);
    (p.is_absolute() && p.is_dir())
        .then(|| p.to_path_buf())
        .ok_or_else(|| "folder".into())
}

fn file(path: &str) -> Result<PathBuf, String> {
    let p = Path::new(path);
    (p.is_absolute() && p.is_file())
        .then(|| p.to_path_buf())
        .ok_or_else(|| "file".into())
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Windows paths of the official VPN clients.
fn program_files(rest: &str) -> String {
    let base = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());
    format!("{base}\\{rest}")
}

fn git(root: &str, args: &[&str]) -> Result<Job, String> {
    // A repository's own configuration must not start programs on read.
    let mut all = vec![
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.quotepath=false",
        "--no-pager",
    ];
    all.extend_from_slice(args);
    let mut job = Job::new("", "git", &all);
    job.cwd = Some(folder(root)?);
    Ok(job)
}

/// An unused folder next to the archive.
fn extract_target(archive: &Path) -> PathBuf {
    let stem = archive
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 0;
    loop {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let target = archive.with_file_name(format!("{stem}_extracted{suffix}"));
        if !target.exists() {
            return target;
        }
        n += 1;
    }
}

/// Builds the job for `kind` such as `net.ping`. The result goes to the panel
/// named by the part before the dot.
pub fn build(kind: &str, args: &[&str]) -> Result<Job, String> {
    let a = |i: usize| args.get(i).copied().unwrap_or("").trim();
    let host = |i: usize| {
        valid_host(a(i))
            .then(|| a(i))
            .ok_or_else(|| "host".to_string())
    };
    let name = |i: usize| {
        valid_name(a(i))
            .then(|| a(i))
            .ok_or_else(|| "name".to_string())
    };
    let ps = |script: &str| Job::powershell("", script);
    let mut job = match kind {
        "net.ping" => Job::new("", "ping.exe", &["-n", "4", host(0)?]),
        "net.trace" => Job::new("", "tracert.exe", &["-d", "-h", "30", host(0)?]),
        "net.dns" => Job::new("", "nslookup.exe", &[host(0)?]),
        "net.ip" => Job::new("", "ipconfig.exe", &["/all"]),
        "net.publicip" => Job::new("", "curl", &["-q", "-sS", "--max-time", "15", "https://api.ipify.org"]),
        "sys.info" => ps("Get-CimInstance Win32_OperatingSystem | Format-List Caption,Version,\
            @{n='RAM total, GB';e={[math]::Round($_.TotalVisibleMemorySize/1MB,1)}},\
            @{n='RAM free, GB';e={[math]::Round($_.FreePhysicalMemory/1MB,1)}},LastBootUpTime;\
            Get-CimInstance Win32_Processor | Format-List Name,NumberOfCores,NumberOfLogicalProcessors,LoadPercentage;\
            Get-CimInstance Win32_VideoController | Format-List Name,DriverVersion"),
        "sys.processes" => ps("Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 40 \
            Id,ProcessName,@{n='RAM MB';e={[math]::Round($_.WorkingSet64/1MB)}},@{n='CPU s';e={[math]::Round($_.CPU)}} \
            | Format-Table -AutoSize | Out-String -Width 120"),
        "sys.browser" => ps("Get-Process RUSTERA.Browser,rustera-browser,msedgewebview2 -ErrorAction SilentlyContinue \
            | Select-Object Id,ProcessName,@{n='RAM MB';e={[math]::Round($_.WorkingSet64/1MB)}} \
            | Format-Table -AutoSize | Out-String -Width 120;'msedgewebview2 includes other applications'"),
        "disk.volumes" => ps("Get-Volume | Select-Object DriveLetter,FileSystemLabel,FileSystem,HealthStatus,\
            @{n='Size GB';e={[math]::Round($_.Size/1GB,1)}},@{n='Free GB';e={[math]::Round($_.SizeRemaining/1GB,1)}} \
            | Format-Table -AutoSize | Out-String -Width 140"),
        "disk.physical" => ps("Get-PhysicalDisk | Select-Object FriendlyName,MediaType,HealthStatus,OperationalStatus,\
            @{n='Size GB';e={[math]::Round($_.Size/1GB)}} | Format-Table -AutoSize | Out-String -Width 140"),
        "dev.usb" => ps("Get-CimInstance Win32_PnPEntity | Where-Object {$_.PNPDeviceID -like 'USB*'} | ForEach-Object {\
            $v=if($_.PNPDeviceID -match 'VID_([0-9A-F]{4})'){$Matches[1]}else{'----'};\
            $i=if($_.PNPDeviceID -match 'PID_([0-9A-F]{4})'){$Matches[1]}else{'----'};\
            \"VID $v  PID $i  $($_.Status)  $($_.Name)\"}"),
        "dev.com" => ps("$n=[IO.Ports.SerialPort]::GetPortNames();if(!$n){'No COM ports'};$n;\
            Get-CimInstance Win32_PnPEntity | Where-Object {$_.Name -match '\\(COM\\d+\\)'} | ForEach-Object {$_.Name}"),
        "docker.ps" => Job::new("", "docker", &["ps", "-a"]),
        "docker.images" => Job::new("", "docker", &["images"]),
        "docker.compose" => Job::new("", "docker", &["compose", "ls", "-a"]),
        "docker.start" => Job::new("", "docker", &["start", name(0)?]),
        "docker.stop" => Job::new("", "docker", &["stop", name(0)?]),
        "docker.restart" => Job::new("", "docker", &["restart", name(0)?]),
        "docker.logs" => Job::new("", "docker", &["logs", "--tail", "200", name(0)?]),
        "git.status" => git(a(0), &["status", "--short", "--branch"])?,
        "git.diff" => git(a(0), &["diff", "--no-ext-diff", "--no-textconv"])?,
        "git.staged" => git(a(0), &["diff", "--cached", "--no-ext-diff", "--no-textconv"])?,
        "git.log" => git(a(0), &["log", "--oneline", "--decorate", "-50"])?,
        "git.branches" => git(a(0), &["branch", "-a", "-vv"])?,
        "git.add" => git(a(0), &["add", "-A"])?,
        "git.switch" => git(a(0), &["switch", name(1)?])?,
        "git.commit" => {
            if a(1).is_empty() {
                return Err("message".into());
            }
            git(a(0), &["commit", "-m", a(1)])?
        }
        "term.ps" | "term.wsl" => {
            let command = args.get(1).copied().unwrap_or("");
            if command.trim().is_empty() {
                return Err("command".into());
            }
            let mut job = if kind == "term.ps" {
                // Output stays in the console code page, which the runner decodes.
                Job::new("", "powershell.exe", &["-NoProfile", "-NonInteractive", "-EncodedCommand",
                    &crate::process::encode_script("$ProgressPreference='SilentlyContinue';\
                     Invoke-Expression $env:RUSTERA_COMMAND")])
                    .env("RUSTERA_COMMAND", command)
            } else {
                Job::new("", "wsl.exe", &["-e", "sh", "-lc", command]).env("WSL_UTF8", "1")
            };
            job.cwd = Some(folder(a(0))?);
            job.timeout_secs = 300;
            job
        }
        "arc.list" => Job::new("", "tar", &["-tf", &text(&file(a(0))?)]),
        "arc.extract" => {
            let archive = file(a(0))?;
            let target = extract_target(&archive);
            std::fs::create_dir(&target).map_err(|e| e.to_string())?;
            let mut job = Job::new("", "tar", &["-xvf", &text(&archive), "-C", &text(&target)]);
            job.timeout_secs = 600;
            job
        }
        "arc.create" => {
            let source = folder(a(0))?;
            let (Some(parent), Some(leaf)) = (source.parent(), source.file_name()) else {
                return Err("folder".into());
            };
            let leaf = leaf.to_string_lossy().into_owned();
            let target = crate::downloads::unique_path(parent, &format!("{leaf}.zip"), |p| p.exists());
            let mut job = Job::new("", "tar", &["-a", "-cf", &text(&target), "-C", &text(parent),
                &format!("./{leaf}")]);
            job.timeout_secs = 600;
            job
        }
        "db.query" => {
            let db = text(&file(a(0))?);
            let sql = a(1);
            // Dot commands and options are not SQL.
            if sql.is_empty() || sql.starts_with(['.', '-']) || sql.contains("\n.") {
                return Err("sql".into());
            }
            let mut list = vec!["-safe", "-header", "-column"];
            if a(2) != "1" {
                list.push("-readonly");
            }
            list.extend([db.as_str(), sql]);
            Job::new("", "sqlite3", &list)
        }
        "vpn.wg_up" => {
            let conf = file(a(0))?;
            let conf = text(&conf);
            if !conf.to_ascii_lowercase().ends_with(".conf") || conf.contains('"') {
                return Err("file".into());
            }
            ps("Start-Process -Verb RunAs -Wait -FilePath $env:RUSTERA_EXE -ArgumentList \
                '/installtunnelservice',('\"'+$env:RUSTERA_CONF+'\"');\
                'Request sent. Check the status.'")
                .env("RUSTERA_EXE", &program_files("WireGuard\\wireguard.exe"))
                .env("RUSTERA_CONF", &conf)
        }
        "vpn.wg_down" => ps("Start-Process -Verb RunAs -Wait -FilePath $env:RUSTERA_EXE -ArgumentList \
            '/uninstalltunnelservice',$env:RUSTERA_NAME;'Request sent. Check the status.'")
            .env("RUSTERA_EXE", &program_files("WireGuard\\wireguard.exe"))
            .env("RUSTERA_NAME", name(0)?),
        "vpn.wg_status" => ps("$s=Get-Service ('WireGuardTunnel$'+$env:RUSTERA_NAME) -ErrorAction SilentlyContinue;\
            if($s){\"Tunnel service: $($s.Status)\"}else{'Tunnel is not installed (not connected)'}")
            .env("RUSTERA_NAME", name(0)?),
        // OpenVPN GUI finds profiles by file name in its own config folders.
        "vpn.ovpn_up" => ps("Start-Process $env:RUSTERA_EXE -ArgumentList '--command','connect',$env:RUSTERA_NAME;\
            'Request sent to OpenVPN GUI. Check its window for the real state.'")
            .env("RUSTERA_EXE", &program_files("OpenVPN\\bin\\openvpn-gui.exe"))
            .env("RUSTERA_NAME", name(0)?),
        "vpn.ovpn_down" => ps("Start-Process $env:RUSTERA_EXE -ArgumentList '--command','disconnect',$env:RUSTERA_NAME;\
            'Request sent to OpenVPN GUI.'")
            .env("RUSTERA_EXE", &program_files("OpenVPN\\bin\\openvpn-gui.exe"))
            .env("RUSTERA_NAME", name(0)?),
        "vpn.network" => ps("Get-NetIPConfiguration | ForEach-Object {\"$($_.InterfaceAlias): \
            IP $($_.IPv4Address.IPAddress -join ', ')  DNS $($_.DNSServer.ServerAddresses -join ', ')\"}"),
        _ => return Err("unknown".into()),
    };
    job.tag = format!("out:{}", kind.split('.').next().unwrap_or(""));
    Ok(job)
}

/// Windows tools opened on request. Only these fixed programs can be started.
pub fn system_tool(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match name {
        "taskmgr" => ("taskmgr.exe", &[]),
        "devices" => ("mmc.exe", &["devmgmt.msc"]),
        "disks" => ("mmc.exe", &["diskmgmt.msc"]),
        "services" => ("mmc.exe", &["services.msc"]),
        "network" => ("control.exe", &["ncpa.cpl"]),
        "apps" => ("control.exe", &["appwiz.cpl"]),
        "calculator" => ("calc.exe", &[]),
        "snip" => ("snippingtool.exe", &[]),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_option_injection() {
        for bad in ["", "-t", "/t", "a b", "a;b", "a&b", "$(x)", "a\"b"] {
            assert!(build("net.ping", &[bad]).is_err(), "{bad}");
            assert!(build("docker.stop", &[bad]).is_err(), "{bad}");
        }
        assert_eq!(build("net.ping", &["example.com"]).unwrap().tag, "out:net");
        assert!(build("nope", &[]).is_err());
        assert!(build("term.ps", &["relative", "dir"]).is_err());
    }

    #[test]
    fn user_text_never_enters_scripts() {
        let dir = std::env::temp_dir();
        let d = dir.to_str().unwrap();
        let job = build("term.ps", &[d, "Write-Output \"x\""]).unwrap();
        assert_eq!(job.env[0].1, "Write-Output \"x\"");
        let plain = build("term.ps", &[d, "other"]).unwrap();
        assert_eq!(job.args, plain.args);
        let a = build("vpn.wg_status", &["wg0"]).unwrap();
        let b = build("vpn.wg_status", &["home"]).unwrap();
        assert_eq!(a.args, b.args);
    }

    #[cfg(unix)]
    #[test]
    fn git_database_and_archive() {
        use crate::process::run;
        let root = std::env::temp_dir().join(format!("rustera-tools-{}", std::process::id()));
        let src = root.join("proj");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), "hello").unwrap();
        let s = src.to_str().unwrap();
        assert!(std::process::Command::new("git")
            .args(["init", "-q", s])
            .status()
            .unwrap()
            .success());
        let status = run(&build("git.status", &[s]).unwrap());
        assert!(
            status.success && status.output.contains("a.txt"),
            "{}",
            status.output
        );
        assert!(build("git.commit", &[s, ""]).is_err());
        assert!(build("git.switch", &[s, "--force"]).is_err());
        let db = src.join("a.txt");
        assert!(build("db.query", &[db.to_str().unwrap(), ".shell id"]).is_err());
        assert!(build("db.query", &[db.to_str().unwrap(), "select 1"])
            .unwrap()
            .args
            .contains(&"-readonly".into()));
        // GNU tar picks the format from the suffix just like Windows tar.
        let tar = root.join("x.tar");
        assert!(std::process::Command::new("tar")
            .args(["-cf", tar.to_str().unwrap(), "-C", s, "a.txt"])
            .status()
            .unwrap()
            .success());
        let r = run(&build("arc.extract", &[tar.to_str().unwrap()]).unwrap());
        assert!(r.success, "{}", r.output);
        assert_eq!(
            std::fs::read_to_string(root.join("x_extracted/a.txt")).unwrap(),
            "hello"
        );
        let again = build("arc.extract", &[tar.to_str().unwrap()]).unwrap();
        assert!(again.args.last().unwrap().ends_with("x_extracted (1)"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
