# darwin-ocean: iOS 16 on the Motorola moto g(7) power (`ocean`)

An experimental port of Apple's XNU kernel and an iOS 16.7 userland to the
**Motorola moto g(7) power** (`ocean`, XT1955-2, Qualcomm SDM632 / Snapdragon
632, Adreno 506). It starts from the MSM8953 work of
[ios-rebivincek](https://github.com/rebopawl-official/ios-rebivincek), which is
built on [ios-sweet](https://github.com/dipa-studio/ios-sweet) and
[HackiOS](https://github.com/oosexgang/hakios-xnu-kernel).

> **Status: the iOS root boots from `userdata`.** XNU mounts the HFS+ root,
> backboardd opens AppleCLCD (720×1520, packed 24 bpp) and presents frames, and
> SpringBoard reaches the **iOS Home screen**, and the **NT36672A touchscreen
> works**: the lock screen was swiped open and a search UI opened. LaunchServices
> finishes; a seeded TCC database stopped the `assetsd` Photos-access crash loop
> and the bounding-path abort. The Adreno 506 kernel driver passes its 4/4
> self-test, and Mesa/topaz GLES renders the UI through it (readback-bound,
> roughly 2-10 fps); the separate `gputest` binary still SIGBUSes. Audio and
> Wi-Fi are not there yet. The base port
> boots on the Redmi 5 Plus (`vince`) with an Adreno 506 GLES path; that is proof
> for `vince`, not for `ocean`. Every other area stays `unknown` until a log,
> capture or photo from the phone shows otherwise.

## The phone

| | |
|---|---|
| Model / codename | moto g(7) power, XT1955-2 / `ocean` |
| SoC | Qualcomm **SDM632 / Snapdragon 632**, platform `msm8953`; 4× Cortex-A73 + 4× Cortex-A53, ARMv8.0-A |
| GPU | **Adreno 506** (`Adreno506v1`); Mesa freedreno + the msm DRM driver |
| RAM | 4 GB class, 3.66 GiB visible |
| Storage | eMMC 5.1, A/B partitions, 64 GB class |
| Display | **720×1520**, CSOT `mipi_mot_vid_csot_720p_622`, DSI video mode; Android fb0 is 32 bpp/stride 2944, LK's splash console is packed 24 bpp/stride 2160; backlight controller to verify (mainline says LM3697, downstream says KTD3136) |
| Touch | **Novatek NT36xxx** (`NVTCapacitiveTouchScreen`) |
| Wi-Fi / BT | Qualcomm WCNSS / Pronto (`WCN36xx` family); exact RF SKU still unknown |
| Audio | WCD9335 codec + TFA9874 speaker amplifier |
| Modem | Snapdragon X9 LTE, integrated |
| Bootloader | Unlocked on this unit; `fastboot boot` is the intended bring-up path |

The mainline ocean DTS lists an Ilitek touch controller. The live phone says
Novatek, so the phone is authoritative and early bring-up must verify it.

## How it boots

Same shape as the base port:

```text
Motorola LK -> fastboot boot (Android boot image)
            -> ocean loader/shim (arm64 Image header + the phone's DTB)
            -> XNU Mach-O + Apple Device Tree + boot-args in the ramdisk
            -> XNU -> IOKit -> eMMC root -> launchd
```

Nothing is flashed during bring-up. The iOS root goes into `userdata` only at a
later step, which erases Android's data, and only after a backup and an explicit
yes.

## What is inherited, and what must change

Inherited from the base `vince` port (to be revalidated on `ocean`):

- XNU built with 4 KiB pages, GICv2, the architected timer and PSCI SMP.
- Qualcomm SDHCI/eMMC driver, GPT root device and the persistent eMMC console log.
- LK framebuffer presentation through a CPU shadow surface.
- Adreno 506 kernel GPU service (`VinceGPU`) and Mesa freedreno GLES userland.
- USB ECM live console and panic logging.

Ocean-specific work:

1. **Memory map and board config** from the ocean DTS trees (mainline and
   Motorola's downstream kernel), plus the LK load addresses from a stock boot
   image.
2. **Display**: CSOT 720×1520 panel, 32 bpp, stride 2944, not the `vince`
   1080×2160 packed-24-bpp layout.
3. **Touch**: Novatek NT36xxx, not the `vince` Synaptics RMI4.
4. **CPU topology**: two clusters (A73 + A53) and their clock/regulator plan.
5. **Wi-Fi/BT, audio, battery and thermal**: WCNSS, WCD9335 + TFA9874, PMI8950
   power.

## Debugging

`tools/oceantool` is the single entry point. Native boots go through
[`op10tool`](https://github.com/akshaynexus/iOSPlus10) for the USB command
server and boot log; hosted/adb boots go through
[`oneios-tool`](https://github.com/akshaynexus/OneiOS). See
[tools/oceantool/README.md](tools/oceantool/README.md).

Every image during bring-up keeps the persistent eMMC console log, the
on-screen diagnostics, the early framebuffer console and the USB live log, so a
hang or panic is readable instead of guessed at.

## Tracker

The iOSOnAnd page: <https://hackios.appaiproxy.com/device/moto-g-7-power>

Only proven states are recorded there. A host build or QEMU run is never
device proof.

## References and credits

See [REFS.md](REFS.md) for pinned repositories and [LICENSING.md](LICENSING.md)
for the mixed licensing of this tree. The base port's
original documentation is kept in [docs/VINCE-BASE.md](docs/VINCE-BASE.md) and
its notes in [docs/VINCE-NOTES.md](docs/VINCE-NOTES.md).

This tree mixes APSL-2.0 XNU patches, MIT userland, GPL hardware references and
vendor firmware that is **not** in the repository. Keep the notices and credit
what is reused.
