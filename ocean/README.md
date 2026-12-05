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

## Build the diagnostic image

The kernel checkout is in `refs/android_kernel_motorola_sdm632`:

```sh
ocean/tools/mk-diag-img.sh refs/android_kernel_motorola_sdm632 /tmp/ocean-diag.img
```

It builds the shim, generates the PVT1 row DTB (board-id `0x43 0xC100`), and
packs a dummy ramdisk whose payload version is 0, so the loader prints the
banner and halts instead of jumping. The DTB is vendor-derived: **do not
commit it**.

The first two boots showed garbage at Android's fb0 format (32 bpp, stride
2944) and a readable **`OCEAN M1`** banner at LK's 24 bpp / stride 2160 format.

## Build an XNU image

After the `xnu` workflow has produced `kernel.development.sweet`:

```sh
OCEAN_DTB=/tmp/ocean-pvt1.dtb ocean/tools/mk-xnu-img.sh \
  kernel.development.sweet /tmp/ocean-xnu.img
```

This builds the ocean ADT (`ocean/tools/mkadt_ocean.py`), packs the payload,
and wraps it with the ocean loader and DTB. The default boot-args are
`debug=0xc serial=3 cpus=1 keepsyms=1 wdt=-1`.

## First boot (ask first)

This is a RAM-only boot. It does not flash anything, but it runs code on the
phone and must be approved with the exact command:

```sh
adb reboot bootloader
fastboot boot /tmp/ocean-diag.img
```

Expected: the screen is cleared and shows the ocean loader banner, framebuffer
information, then a payload error. A normal reboot returns to Android.
