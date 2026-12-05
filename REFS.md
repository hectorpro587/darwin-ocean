# References for the ocean port

Pinned 2026-12-05 for the Motorola moto g(7) power (`ocean`, XT1955-2,
SDM632/MSM8953, Adreno 506). `refs/` is gitignored; the clones there are
shallow and only for reading.

## Base

| Repo | Ref | Commit | License | Why |
|---|---|---|---|---|
| `hectorpro587/darwin-ocean` (fork of `rebopawl-official/ios-rebivincek`) | `vince` -> `ocean` | `208510810f6a7f17fa2686403b513e19fa008f63` | APSL-2.0 XNU patches; MIT userland; see `CREDITS.md` and `vince/NOTICE.md` | Boots XNU on MSM8953 with `fastboot boot`, Adreno 506 GLES, eMMC, display and SpringBoard. |

## Cloned references

| Repo | Ref | Commit | License | Why |
|---|---|---|---|---|
| `dipa-studio/ios-sweet` | default | `45263bee51df4a0f55cdf9c649af886399488ddb` | MIT | XNU port lineage the base is built on. |
| `bodammadob/UniXNU-onclite` | `main` | `3fdceedfb8818db05e8452206aa30101e8593de9` | No license file found; reference only | Redmi 7, the exact SDM632/MSM8953 chip. Board packaging and MSM8953 UEFI notes. |
| `TODOCRACK/Daisy_XNU16` | default | `b2ce4675271d11f9644c6a64883518fcb15da154` | No license file found; reference only | Mi A2 Lite, MSM8953 + Adreno 506: boot, touch and battery reports. |
| `LineageOS/android_device_motorola_ocean` | `lineage-23.0` | `93ca541eee90c8949ad7110d58aad8d5a2474f01` | Check tree (`LICENSE` absent at top level) | The device's Android board files, panel/touch/audio configuration. |
| `LineageOS/android_device_motorola_sdm632-common` | `lineage-23.0` | `7c003acf7ae64f4c375a1a37192a809cf82f1d3e` | Check tree | Shared Moto SDM632 configuration and proprietary-file list. |

## Remote references (not cloned)

| Repo | Ref | Commit | License | Why |
|---|---|---|---|---|
| `LineageOS/android_kernel_motorola_sdm632` | `lineage-23.0` | `2dba45b8e247958d5a1b15b33c6064c15af4983e` | GPL-2.0 | Downstream ocean DTS, eMMC, touch (Novatek NT36xxx), panel, WCNSS and audio codec drivers. Also cloned shallow with sparse checkout at `refs/android_kernel_motorola_sdm632`. |
| `torvalds/linux` | `master` | `b95a6d4916b4ac6812a0d7b848b04d3bff185d83` | GPL-2.0 | `arch/arm64/boot/dts/qcom/sdm632-motorola-ocean.dts` and `msm8953.dtsi` (mainline hardware description). |
| `Project-Silicium/Mu-Silicium` | `main` | `5588e3fe68159d37e795c42c7840e323d06b8dc2` | BSD-2-Clause, GPL drivers | Checked `Status.md`: no ocean/SDM632 entry. |
| `mesa/mesa` | `main` | `aef7195d4f0eb45087c1d3c2baa596595efe6d96` | MIT | freedreno (Adreno 5xx) OpenGL ES driver. |
| `akshaynexus/iOSPlus10` | `main` | `146e889430bab755329dde7104cc0fa002f44bfb` | MIT | `op10tool` (ctl/bootlog), boot-log and panic-over-USB patches. |
| `akshaynexus/OneiOS` | `main` | `4acd2d968e577a1808da32bfc96ceb52aa2f8a33` | MIT | `oneios-tool` and the `oneios-*` crates used by the debug CLI. |
| `Jagaimozito/ios-vayu` | `main` | `d819160ca06f045057b7118b6abb4b94408c1240` | Check tree | Novatek NT36675 touch (tracker cites commit `2ee546b`); SPI, not ocean's I2C. |
| `denis0001-dev/hackios-xnu-citrus` | `main` | `116805601fe4a402d13ef7ac37bb158a18ca52eb` | Check tree | Novatek host-download touch work on the HackiOS citrus port. |

## Hardware notes

- The live phone reports `NVTCapacitiveTouchScreen` and a CSOT panel
  `mipi_mot_vid_csot_720p_622`; the mainline ocean DTS says Ilitek. Trust the
  phone for touch and verify the panel in early bring-up.
- Wi-Fi/Bluetooth is Qualcomm WCNSS/Pronto (`WCN36xx` family). The exact RF SKU
  is not proven yet.
- Audio is WCD9335 with a TFA9874 speaker amplifier.
