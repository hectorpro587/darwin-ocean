# Working on darwin-ocean

This repository ports iOS/Darwin to the **Motorola moto g(7) power** (`ocean`,
XT1955-2, Qualcomm SDM632 / Snapdragon 632, Adreno 506, MSM8953 family).

- Read `NOTES.md` and `REFS.md` before starting. `NOTES.md` is the active handoff:
  record commits, CI run IDs, exact build/boot results and unfinished work, and
  distinguish observations from guesses.
- The user switches agents frequently. Update `NOTES.md` after each milestone
  and before stopping.
- Commit completed changes. Use `gh` for GitHub Actions kernel builds and logs.
- Boot bring-up uses temporary `fastboot boot` images only. **Never** run
  `fastboot flash`, `erase`, `format`, `unlock`, `repartition`, `wipe` or
  `set_active`. A reboot must always bring Android back.
- **Ask before every phone boot or write.** `fastboot boot` runs code on the
  phone; show the exact command and wait for a yes.
- Writing the iOS root into `userdata` erases Android's data. It needs a backup
  and an explicit yes first. Keep bootloaders, recovery, modem, persist and the
  backups intact.
- Keep device dumps, serial numbers, IMEI/MEID, MAC addresses, carrier data and
  downloaded Apple artifacts out of git.

## iOSOnAnd tracker

This port is tracked at <https://hackios.appaiproxy.com/device/moto-g-7-power>
(slug confirmed when the repo is registered).

Follow the tracker skill at `.claude/skills/iosonand-tracker/SKILL.md` (latest:
<https://hackios.appaiproxy.com/SKILL.md>). The user's preferences live outside
the repo in `~/.config/iosonand/agent-prefs.json`; currently `updates=ask` and
`posts=ask`, so show the exact command and detail and wait for a yes.

- Only claim what a log, capture or pushed document shows. `works` requires
  proof from the phone; a host test or QEMU run is never device proof.
- Always ask and show the file and caption before uploading any image or video.
- Never commit `cli.mjs`, `TRACKER_TOKEN`, `~/.config/iosonand/tokens.json`,
  `TRACKER_QUEUE.md` or `.env*`.

## Languages and crates

Rust first. Import existing crates instead of rewriting logic:

1. Popular crates.io libraries for standard formats and protocols (`clap`,
   `serde`, `anyhow`, `object`, `goblin`, `gimli`, `addr2line`, `plist`,
   `flate2`, `lzfse_rust`, `lzma-rs`, `zip`, `ureq`, `uefi`, ...).
2. Crates from the reference workspaces as pinned Cargo git dependencies
   (`oneios-*`, `xh-core`, `xnuloader`, ... from
   <https://github.com/akshaynexus/OneiOS>).
3. Existing Rust CLIs via Cargo (`op10tool` from
   <https://github.com/akshaynexus/iOSPlus10>, `oneios-tool` from OneiOS).

Write new Rust only where nothing above fits, and add it as a subcommand of
`tools/oceantool` in the same style. C or C++ only where Rust cannot go: XNU
itself, IOKit's C++ interfaces, patches to existing C/C++ code, and vendor ABIs.
No Python in anything that ships or runs on the phone; small development
scripts are fine. Credit and license everything reused.
