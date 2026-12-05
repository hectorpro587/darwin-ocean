//! oceantool: one debug entry point for the darwin-ocean port.
//!
//! Native boots use the USB Ethernet console of the port (`op10tool` for the
//! command server and boot log). Hosted boots use adb (`oneios-tool`). This
//! tool only composes those programs; it does not reimplement them.

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use flate2::write::GzEncoder;
use flate2::Compression;
use sha1::{Digest, Sha1};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};

const OP10TOOL_HINT: &str = "cargo install --git https://github.com/akshaynexus/iOSPlus10 op10tool";
const ONEIOS_TOOL_HINT: &str =
    "cargo install --git https://github.com/akshaynexus/OneiOS oneios-tool";

// Android boot image v0 values for ocean, from
// android_device_motorola_sdm632-common/BoardConfigCommon.mk:
// BOARD_KERNEL_BASE 0x80000000, BOARD_KERNEL_OFFSET 0x8000, page 2048,
// and mkbootimg's default ramdisk/second/tags offsets.
const BOOT_PAGE: u32 = 2048;
const KERNEL_ADDR: u32 = 0x8000_8000;
const RAMDISK_ADDR: u32 = 0x8100_0000;
const SECOND_ADDR: u32 = 0x80f0_0000;
const TAGS_ADDR: u32 = 0x8000_0100;
const OS_VERSION: u32 = 0x2000_019b; // 16.0.0, as the stock image
const STOCK_CMDLINE: &str = concat!(
    "androidboot.hardware=qcom msm_rtb.filter=0x237 ehci-hcd.park=3 ",
    "lpm_levels.sleep_disabled=1 androidboot.bootdevice=7824900.sdhci loop.max_part=7 ",
    "androidboot.init_fatal_reboot_target=recovery printk.devkmsg=on ",
    "console=ttyMSM0,115200,n8 androidboot.console=ttyMSM0 earlycon=msm_serial_dm,0x78af000"
);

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
    /// Pack a loader + device tree + ramdisk into an Android boot image (no flashing)
    BootImage(BootImage),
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

#[derive(Args, Debug)]
struct BootImage {
    /// The arm64 loader (an Image with the ARM64 magic)
    #[arg(long, value_name = "IMAGE")]
    loader: PathBuf,
    /// The device tree appended after the gzipped loader
    #[arg(long, value_name = "DTB")]
    dtb: PathBuf,
    /// Ramdisk/payload
    #[arg(long, value_name = "FILE")]
    ramdisk: PathBuf,
    /// Output boot image
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    /// Android bootloader command line (not XNU boot-args)
    #[arg(long, default_value = STOCK_CMDLINE, value_name = "TEXT")]
    boot_cmdline: String,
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
        Command::BootImage(a) => boot_image(a),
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

fn boot_image(a: BootImage) -> Result<()> {
    let loader = fs::read(&a.loader).with_context(|| format!("read {}", a.loader.display()))?;
    if loader.len() < 60 || &loader[56..60] != b"ARM\x64" {
        bail!(
            "{} is not an arm64 Image (magic ARM\\x64 at offset 56)",
            a.loader.display()
        );
    }
    let dtb = fs::read(&a.dtb).with_context(|| format!("read {}", a.dtb.display()))?;
    if dtb.len() < 4 || dtb[..4] != [0xd0, 0x0d, 0xfe, 0xed] {
        bail!("{} is not a flattened device tree", a.dtb.display());
    }
    let ramdisk = fs::read(&a.ramdisk).with_context(|| format!("read {}", a.ramdisk.display()))?;

    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    gz.write_all(&loader).context("gzip loader")?;
    let mut kernel = gz.finish().context("gzip loader")?;
    kernel.extend_from_slice(&dtb);

    let image = make_boot_img(&kernel, &ramdisk, &a.boot_cmdline)?;
    fs::write(&a.out, &image).with_context(|| format!("write {}", a.out.display()))?;
    println!(
        "wrote {} ({} bytes): loader {} + dtb {}, ramdisk {}",
        a.out.display(),
        image.len(),
        loader.len(),
        dtb.len(),
        ramdisk.len()
    );
    Ok(())
}

fn pad(mut v: Vec<u8>) -> Vec<u8> {
    let page = BOOT_PAGE as usize;
    let rem = v.len() % page;
    if rem != 0 {
        v.resize(v.len() + page - rem, 0);
    }
    v
}

fn make_boot_img(kernel: &[u8], ramdisk: &[u8], cmdline: &str) -> Result<Vec<u8>> {
    let klen: u32 = kernel.len().try_into().context("kernel too large")?;
    let rlen: u32 = ramdisk.len().try_into().context("ramdisk too large")?;
    if cmdline.len() >= 512 {
        bail!(
            "boot cmdline is {} bytes, the header allows 511",
            cmdline.len()
        );
    }

    let mut h = Vec::with_capacity(1632);
    h.extend_from_slice(b"ANDROID!");
    for v in [
        klen,
        KERNEL_ADDR,
        rlen,
        RAMDISK_ADDR,
        0,
        SECOND_ADDR,
        TAGS_ADDR,
        BOOT_PAGE,
        0,
        OS_VERSION,
    ] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    let name = b"ocean-m1";
    h.extend_from_slice(name);
    h.resize(h.len() + 16 - name.len(), 0);
    let mut cmd = [0u8; 512];
    cmd[..cmdline.len()].copy_from_slice(cmdline.as_bytes());
    h.extend_from_slice(&cmd);

    let mut sha = Sha1::new();
    for blob in [kernel, ramdisk] {
        sha.update(blob);
        sha.update((blob.len() as u32).to_le_bytes());
    }
    sha.update(0u32.to_le_bytes());
    h.extend_from_slice(&sha.finalize());
    h.resize(h.len() + 32 - 20, 0);
    h.resize(h.len() + 1024, 0);
    assert_eq!(h.len(), 1632);

    let mut out = pad(h);
    out.extend_from_slice(&pad(kernel.to_vec()));
    out.extend_from_slice(&pad(ramdisk.to_vec()));
    Ok(out)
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
    fn boot_image_is_a_padded_v0_header() {
        let img = make_boot_img(b"kernel", b"ramdisk", "console=ttyMSM0").unwrap();
        assert_eq!(&img[..8], b"ANDROID!");
        assert_eq!(u32::from_le_bytes(img[8..12].try_into().unwrap()), 6);
        assert_eq!(
            u32::from_le_bytes(img[12..16].try_into().unwrap()),
            KERNEL_ADDR
        );
        assert_eq!(u32::from_le_bytes(img[16..20].try_into().unwrap()), 7);
        assert_eq!(
            u32::from_le_bytes(img[20..24].try_into().unwrap()),
            RAMDISK_ADDR
        );
        assert_eq!(
            u32::from_le_bytes(img[28..32].try_into().unwrap()),
            SECOND_ADDR
        );
        assert_eq!(
            u32::from_le_bytes(img[32..36].try_into().unwrap()),
            TAGS_ADDR
        );
        assert_eq!(
            u32::from_le_bytes(img[36..40].try_into().unwrap()),
            BOOT_PAGE
        );
        assert_eq!(img.len(), 3 * BOOT_PAGE as usize);
        assert_eq!(&img[2048..2054], b"kernel");
        assert_eq!(&img[4096..4103], b"ramdisk");
    }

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
