# oceantool

One debug entry point for the `darwin-ocean` port. It composes the existing
Rust tools instead of reimplementing them:

- **native boot** (`fastboot boot`): [`op10tool`](https://github.com/akshaynexus/iOSPlus10)
  for the USB command server (UDP 5141) and boot log;
- **hosted boot** (adb): [`oneios-tool`](https://github.com/akshaynexus/OneiOS)
  for phone logs, panic symbolization and staging.

## Install the wrapped tools

```sh
cargo install --git https://github.com/akshaynexus/iOSPlus10 op10tool
cargo install --git https://github.com/akshaynexus/OneiOS oneios-tool
```

`oceantool` finds them in `PATH`, or through `OP10TOOL` / `ONEIOS_TOOL`.

## Commands

```sh
# native: fetch the last 8 boot logs into logs/
oceantool boot-log --last 8

# native: live console over USB Ethernet
oceantool log --follow --save logs/console.txt

# native: panic from the newest boot log
oceantool panic

# native: command server
oceantool ctl ping
oceantool ctl settime
oceantool ctl bootlog

# hosted/adb: session log, follow, panic
oceantool log --hosted --follow
oceantool panic --hosted --kc kernel.kc --xnu xnu.macho

# hosted/adb: anything oneios-tool phone supports
oceantool phone status
oceantool phone log --follow

# pack a loader + DTB + ramdisk into an Android boot image (no flashing)
oceantool boot-image --loader loader.Image --dtb ocean.dtb \
  --ramdisk payload.bin --out ocean-diag.img
```

`boot-image` uses the ocean boot header values from the LineageOS board
configuration: kernel `0x80008000`, ramdisk `0x81000000`, second `0x80f00000`,
tags `0x80000100`, page size 2048.

The native live console needs `192.168.7.1/24` on the USB Ethernet interface;
see the base port's `docs/usb-network.md`.

## Build and test

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
