//! oceantool: one debug entry point for the darwin-ocean port.
//!
//! Native boots use the USB Ethernet console of the port (`op10tool` for the
//! command server and boot log). Hosted boots use adb (`oneios-tool`). This
//! tool only composes those programs; it does not reimplement them.

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};

const OP10TOOL_HINT: &str = "cargo install --git https://github.com/akshaynexus/iOSPlus10 op10tool";
const ONEIOS_TOOL_HINT: &str =
    "cargo install --git https://github.com/akshaynexus/OneiOS oneios-tool";

#[derive(Parser, Debug)]
#[command(
    name = "oceantool",
    version,
    about = "One debug entry point for the darwin-ocean port",
    long_about = "Wraps op10tool (native fastboot boot: USB ctl/boot log) and oneios-tool \
                  (hosted/adb boot: phone log, panic symbolization, staging)."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Fetch and decode the last boot log(s)
    BootLog(BootLog),
    /// Read the console: live over USB for a native boot, or adb for a hosted boot
    Log(Log),
    /// Fetch the last panic and, when a kernel is given, symbolize it
    Panic(Panic),
    /// Send a command to the native kernel over USB (UDP 5141)
    Ctl(Ctl),
    /// Pass a command through to `oneios-tool phone` (adb)
    Phone(Phone),
}

#[derive(Args, Debug)]
struct BootLog {
    /// Native: newest COUNT boots. Hosted: show only the last COUNT lines.
    #[arg(long, value_name = "COUNT")]
    last: Option<usize>,
    /// Use the hosted/adb path (oneios-tool) instead of the native USB path
    #[arg(long)]
    hosted: bool,
    /// Directory for bootlog-<boot>.txt (native)
    #[arg(long, default_value = "logs", value_name = "DIR")]
    out: PathBuf,
}

#[derive(Args, Debug)]
struct Log {
    /// Keep reading (native: UDP 5140; hosted: phone log --follow)
    #[arg(long, short = 'f')]
    follow: bool,
    /// Only the last N lines (hosted) / start this far back (not used natively)
    #[arg(long, value_name = "N")]
    tail: Option<u64>,
    /// Use the hosted/adb path (oneios-tool) instead of the native USB path
    #[arg(long)]
    hosted: bool,
    /// Also append everything read to this host file
    #[arg(long, value_name = "FILE")]
    save: Option<PathBuf>,
    /// Hosted: only panics, faults, crashes and the session end
    #[arg(long)]
    panic: bool,
}

#[derive(Args, Debug)]
struct Panic {
    /// Use the hosted/adb path (oneios-tool) instead of the native USB path
    #[arg(long)]
    hosted: bool,
    /// Hosted: the kernel collection that ran (passed to `oneios-tool log panic --kc`)
    #[arg(long, value_name = "KERNEL.KC")]
    kc: Option<PathBuf>,
    /// Hosted: the unprelinked kernel (passed to `oneios-tool log panic --kernel`)
    #[arg(long, value_name = "XNU.MACHO")]
    xnu: Option<PathBuf>,
    /// Native: directory for bootlog-<boot>.txt
    #[arg(long, default_value = "logs", value_name = "DIR")]
    out: PathBuf,
}

#[derive(Args, Debug)]
struct Ctl {
    #[arg(value_enum)]
    command: CtlCommand,
    /// The phone's address on the USB network
    #[arg(long, default_value = "192.168.7.2")]
    host: String,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CtlCommand {
    Ping,
    Reboot,
    Bootloader,
    Recovery,
    Poweroff,
    Panic,
    Settime,
    Time,
    Log,
    Usbstats,
    Bootlog,
}

impl CtlCommand {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::Reboot => "reboot",
            Self::Bootloader => "bootloader",
            Self::Recovery => "recovery",
            Self::Poweroff => "poweroff",
            Self::Panic => "panic",
            Self::Settime => "settime",
            Self::Time => "time",
            Self::Log => "log",
            Self::Usbstats => "usbstats",
            Self::Bootlog => "bootlog",
        }
    }
}

#[derive(Args, Debug)]
struct Phone {
    /// Arguments for `oneios-tool phone`, e.g. `status`, `log --follow`, `stage FILE`
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

#[derive(Clone, Copy)]
enum External {
    Op10,
    Oneios,
}

impl External {
    fn program(self) -> PathBuf {
        let (var, default) = match self {
            Self::Op10 => ("OP10TOOL", "op10tool"),
            Self::Oneios => ("ONEIOS_TOOL", "oneios-tool"),
        };
        env::var_os(var)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(default))
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Op10 => OP10TOOL_HINT,
            Self::Oneios => ONEIOS_TOOL_HINT,
        }
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::BootLog(a) => boot_log(a),
        Command::Log(a) => log(a),
        Command::Panic(a) => panic(a),
        Command::Ctl(a) => ctl(a),
        Command::Phone(a) => phone(a),
    }
}

fn boot_log(a: BootLog) -> Result<()> {
    if a.hosted {
        let mut args = vec![
            "phone".to_string(),
            "log".to_string(),
            "--file".to_string(),
            "xnuhost".to_string(),
        ];
        if let Some(n) = a.last {
            args.push("--tail".to_string());
            args.push(n.to_string());
        }
        return run_external(External::Oneios, &args, Stdio::inherit());
    }

    fs::create_dir_all(&a.out).with_context(|| format!("create {}", a.out.display()))?;
    let mut args = vec!["bootlog".to_string()];
    if let Some(n) = a.last {
        args.push(n.to_string());
    }
    args.push("--out".to_string());
    args.push(a.out.to_string_lossy().into_owned());
    run_external(External::Op10, &args, Stdio::inherit())
}

fn log(a: Log) -> Result<()> {
    if a.hosted {
        let mut args = vec!["phone".to_string(), "log".to_string()];
        if a.follow {
            args.push("--follow".to_string());
        }
        if let Some(n) = a.tail {
            args.push("--tail".to_string());
            args.push(n.to_string());
        }
        if let Some(p) = &a.save {
            args.push("--save".to_string());
            args.push(p.to_string_lossy().into_owned());
        }
        if a.panic {
            args.push("--panic".to_string());
        }
        return run_external(External::Oneios, &args, Stdio::inherit());
    }

    if !a.follow {
        bail!("native log: use --follow (the live USB console), or --hosted for an adb boot");
    }

    let sock =
        UdpSocket::bind("0.0.0.0:5140").context("bind UDP 5140 (is another usblog running?)")?;
    eprintln!("oceantool: listening on UDP 5140; phone console -> USB Ethernet");
    eprintln!("oceantool: host address 192.168.7.1/24 must be up (see docs/usb-network.md)");

    // Ask the kernel for the last console bytes and the host clock. Both are
    // best effort: the listener should still work if the command server is
    // already dead (for example after a panic).
    if let Err(e) = run_external(
        External::Op10,
        &["ctl".into(), "settime".into()],
        Stdio::null(),
    ) {
        eprintln!("oceantool: settime skipped: {e:#}");
    }
    if let Err(e) = run_external(External::Op10, &["ctl".into(), "log".into()], Stdio::null()) {
        eprintln!("oceantool: log request skipped: {e:#}");
    }

    let mut file = match &a.save {
        Some(path) => Some(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .with_context(|| format!("open {}", path.display()))?,
        ),
        None => None,
    };
    let mut buf = [0u8; 65535];
    loop {
        let (n, _) = sock.recv_from(&mut buf).context("read UDP 5140")?;
        let data = &buf[..n];
        io::stdout().write_all(data).context("write stdout")?;
        io::stdout().flush().ok();
        if let Some(f) = &mut file {
            f.write_all(data).context("write log file")?;
            f.flush().ok();
        }
    }
}

fn panic(a: Panic) -> Result<()> {
    if a.hosted {
        let dir = env::temp_dir().join("oceantool");
        fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        let log = dir.join("panic.log");
        let mut args = vec![
            "phone".to_string(),
            "log".to_string(),
            "--panic".to_string(),
            "--save".to_string(),
            log.to_string_lossy().into_owned(),
        ];
        run_external(
            External::Oneios,
            &args,
            if a.kc.is_some() || a.xnu.is_some() {
                Stdio::null()
            } else {
                Stdio::inherit()
            },
        )?;
        if a.kc.is_none() && a.xnu.is_none() {
            return Ok(());
        }
        args = vec![
            "log".to_string(),
            "panic".to_string(),
            log.to_string_lossy().into_owned(),
        ];
        if let Some(kc) = &a.kc {
            args.push("--kc".to_string());
            args.push(kc.to_string_lossy().into_owned());
        }
        if let Some(xnu) = &a.xnu {
            args.push("--kernel".to_string());
            args.push(xnu.to_string_lossy().into_owned());
        }
        return run_external(External::Oneios, &args, Stdio::inherit());
    }

    fs::create_dir_all(&a.out).with_context(|| format!("create {}", a.out.display()))?;
    let args = vec![
        "bootlog".to_string(),
        "1".to_string(),
        "--out".to_string(),
        a.out.to_string_lossy().into_owned(),
    ];
    run_external(External::Op10, &args, Stdio::inherit())?;
    let newest = newest_file(&a.out)?;
    match newest {
        Some(path) => {
            println!("\n=== {} ===", path.display());
            print!(
                "{}",
                fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?
            );
            Ok(())
        }
        None => bail!("op10tool wrote no boot log in {}", a.out.display()),
    }
}

fn ctl(a: Ctl) -> Result<()> {
    let args = vec![
        "ctl".to_string(),
        a.command.as_str().to_string(),
        "--host".to_string(),
        a.host,
    ];
    run_external(External::Op10, &args, Stdio::inherit())
}

fn phone(a: Phone) -> Result<()> {
    if a.args.is_empty() {
        bail!("phone needs a oneios-tool phone command, e.g. `status` or `log --follow`");
    }
    let mut args = vec!["phone".to_string()];
    args.extend(a.args);
    run_external(External::Oneios, &args, Stdio::inherit())
}

fn run_external(tool: External, args: &[String], stdout: Stdio) -> Result<()> {
    let program = tool.program();
    let status = ProcessCommand::new(&program)
        .args(args)
        .stdout(stdout)
        .status()
        .with_context(|| {
            format!(
                "run {} (install it with: {})",
                program.display(),
                tool.hint()
            )
        })?;
    if !status.success() {
        bail!(
            "{} {} exited with {}",
            program.display(),
            args.join(" "),
            status
        );
    }
    Ok(())
}

fn newest_file(dir: &Path) -> Result<Option<PathBuf>> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(dir).with_context(|| format!("read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let modified = entry.metadata()?.modified()?;
        if best.as_ref().is_none_or(|(t, _)| modified > *t) {
            best = Some((modified, path));
        }
    }
    Ok(best.map(|(_, p)| p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctl_names_match_op10tool() {
        let names: Vec<_> = [
            CtlCommand::Ping,
            CtlCommand::Reboot,
            CtlCommand::Bootloader,
            CtlCommand::Recovery,
            CtlCommand::Poweroff,
            CtlCommand::Panic,
            CtlCommand::Settime,
            CtlCommand::Time,
            CtlCommand::Log,
            CtlCommand::Usbstats,
            CtlCommand::Bootlog,
        ]
        .into_iter()
        .map(CtlCommand::as_str)
        .collect();
        assert_eq!(
            names,
            [
                "ping",
                "reboot",
                "bootloader",
                "recovery",
                "poweroff",
                "panic",
                "settime",
                "time",
                "log",
                "usbstats",
                "bootlog"
            ]
        );
    }
}
