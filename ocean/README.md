# ocean bring-up

Motorola moto g(7) power (`ocean`, XT1955-2), SDM632 / MSM8953, Adreno 506.

**Nothing here has booted on the phone yet.** The first target is a diagnostic
image that prints to the LK splash framebuffer and halts; it does not write
storage and does not start XNU.

## Live hardware (read over adb, 2026-12-05)

- Display: CSOT `mipi_mot_vid_csot_720p_622`, 720×1520, framebuffer
  `0x90001000`. Android fb0 reports 32 bpp/stride 2944; LK's splash console is
  packed 24 bpp/stride 2160 (confirmed by the readable loader banner).
- Touch: Novatek NT36xxx (`NVTCapacitiveTouchScreen`).
- Audio: WCD9335 + TFA9874.
- Storage: eMMC, A/B, `userdata` = `mmcblk0p64` on this unit.
- Bootloader: already unlocked.

## Build the loader

```sh
cd ocean/shim
bash build.sh out
```

## Build the device tree (local only)

The kernel checkout is in `refs/android_kernel_motorola_sdm632`:

```sh
ocean/tools/mk-ocean-dtb.sh refs/android_kernel_motorola_sdm632 /tmp/ocean-pvt1.dtb
```

This produces the PVT1 row DTB (board-id `0x43 0xC100`). It is vendor-derived:
**do not commit it**.

## Pack the diagnostic image

The dummy ramdisk starts with the loader's magic but has payload version 0, so
the loader prints `bad payload header` and halts instead of jumping.

```sh
printf 'SWEETXNU' > /tmp/ocean-dummy.ramdisk
truncate -s 680 /tmp/ocean-dummy.ramdisk

cd tools/oceantool
cargo run -- boot-image \
  --loader ../../ocean/shim/out/loader.Image \
  --dtb /tmp/ocean-pvt1.dtb \
  --ramdisk /tmp/ocean-dummy.ramdisk \
  --out /tmp/ocean-diag.img
```

## First boot (ask first)

This is a RAM-only boot. It does not flash anything, but it runs code on the
phone and must be approved with the exact command:

```sh
adb reboot bootloader
fastboot boot /tmp/ocean-diag.img
```

Expected: the screen is cleared and shows the ocean loader banner, framebuffer
information, then a payload error. A normal reboot returns to Android.
