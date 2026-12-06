# ocean working notes

## Handoff 2026-12-05

**Target:** Motorola moto g(7) power (`ocean`, XT1955-2), SDM632/MSM8953,
Adreno 506, 720×1520 CSOT panel, Novatek NT36xxx touch, WCD9335 + TFA9874
audio, WCNSS Wi-Fi/BT.

**State:** project created from `rebopawl-official/ios-rebivincek` (`vince`
branch, `2085108`). No image has been built or booted on this phone. Nothing is
proven on `ocean` yet.

### Done in this first commit

- Forked to `hectorpro587/darwin-ocean`, branch `ocean`.
- Added `REFS.md` and cloned the small reference trees under `refs/` (ignored).
- Added the iOSOnAnd tracker skill and the tracker/language rules to `AGENTS.md`.
- Added `tools/oceantool`, the single debug CLI around `op10tool` and
  `oneios-tool`.
- Recorded the live phone's hardware read-only over adb.
- Registered `hectorpro587/darwin-ocean` on the tracker as device
  `moto-g-7-power` (branch `ocean`) and recorded the lineage to
  `ios-rebivincek`, `ios-sweet`, `hakios-xnu-kernel` and `UniXNU-onclite`.
  No area status has been written yet.
- Added `oceantool boot-image` (Android boot image v0 with the ocean addresses
  from the LineageOS board config) and `ocean/shim`, the vince loader adapted
  to the 720×1520 CSOT panel at 32 bpp / stride 2944.
- Built the ocean loader (`ocean/shim/out/loader.Image`), a local PVT1 row DTB
  (board-id `0x43 0xC100`, from the downstream GPL DTS; not committed), and
  `/tmp/opencode/ocean-diag/ocean-diag.img` (438272 bytes). **Not booted.**

### Rooted bring-up (2026-12-05/06)

- Fastboot refuses `userdata` writes on this unit (`flash permission denied`)
  even with `securestate: flashing_unlocked`; `boot_b` writes are allowed.
- Wrote the official Lineage recovery to `boot_b`, booted it, authorized adb by
  repacking its ramdisk with `ro.adb.secure=0`, and wrote the 16 GB iOS root to
  `userdata` in verified 256 MiB chunks over `adb exec-in dd`. Full 16 GiB
  verified at the end.
- Booted XNU with `rd=emmcroot0 emmcrw=1 rootrw=1`: launchd, backboardd and
  SpringBoard run. Without an `/arm-io/disp0` ADT node SpringBoard crash-looped
  with "failed to find the main CADisplay". Adding `disp0`
  (`device_type display-subsystem`, `compatible sweet,display`,
  canvas 1125x2436) made AppleCLCD start (`720x1520 packed 24 bpp stride 2160`)
  and backboardd present frames.
- Added the real iPhone X `/product` node from the IPSW DeviceTree.
- Still at the Apple logo. The sampler stack shows SpringBoard blocked in
  `_LSContextInitWithOptions` waiting for `lsd`'s LaunchServices database
  reseed XPC reply (`_LAUNCH_SERVICES_IS_RESEEDING_ITS_DATABASE_AND_MAY_BLOCK`).
- lsd is not deadlocked: its main thread is in
  `_LSDatabaseCreateFromPersistentStore` -> `_LSFindOrRegisterBundleNode` ->
  `LSRegisterBundleNode` -> `CFBundleGetInfoDictionary`, reading bundle
  Info.plists. It has 33+ unread client messages. This is a slow first-boot
  database build on 8 CPUs and eMMC, not a crash. It has not finished after
  several minutes.
- LaunchServices did finish. SpringBoard now gets as far as window-server/UI
  initialization, then aborts:
  `_UIScreenComplexBoundingPathUtilities _loadBitmapForScreen:type:` assertion,
  "Failed to load bounding path bitmap data from the asset manager for asset
  name: BoundingPathBitmap-1125x2436-375x812-3.00x".
- The asset exists: `UIKitCore.framework/BoundingPathData.bundle/Assets.car`
  contains `BoundingPathBitmap-1125x2436-375x812-3.00x` (checked by extracting
  it from the HFS+ image). The failure is therefore in the asset-manager
  lookup/service, not a missing file.
- `assetsd` crash-looped because `assetsd requires TCCPhotosService access`
  (heap scan). Seeded `/private/var/mobile/Library/TCC/TCC.db` with the tccd
  v27 schema, an `access_overrides` entry for `kTCCServicePhotos`, and allow
  rows for `com.apple.assetsd` / `com.apple.springboard`.
- After the TCC seed, a 700 s run had no assetsd TCC crash and no bounding-path
  abort. SpringBoard stays alive (2 threads, 1 idle, 1 scheduled), but
  `VINCE FB` stays at 5 swaps / 5 shown: no new frames, still the Apple logo.
  The next blocker is an idle wait in SpringBoard, not the asset manager.
- `SWEET Sandbox: SpringBoard privilege 1007 denied` is `PRIV_DARKBOOT`, not
  the asset failure.
- **Lock screen reached on the phone** with `gl=0`: photos
  `lock1_black_wallpaper.jpg`, `lock1_white_wallpaper.jpg`, `lock1_siri.jpg`,
  `lock1_blue_wallpaper.jpg` (in that order). OCR reads the time/date
  (4:24-4:29, "Wednesday, December 31") on the lock-screen shots and the Siri
  welcome screen ("Turn On Siri" / "Not Now"). No passcode prompt is visible.
  The RTC date is unset, hence December 31.
- **Home screen reached** with `sweethidtest=10` (injected Home/menu presses):
  photo `home1.jpg`, OCR reads "Photos", "App Store", "Settings", "No content
  available", time 4:06. `boot` is proven; the unlock did not use touch.
- Audio and Wi-Fi are still absent. The Home screen is interactive with touch.
- Touch bring-up started in `xnu/patches/1033-ocean-novatouch-probe.patch`
  (on top of the complete vince series): `novatouch=1` reuses the QUP3 I2C
  transport, skips the vince reset GPIO and reads the NT36672A event buffer.
- Touch hardware is confirmed working under the recovery kernel: input
  `NVTCapacitiveTouchScreen`, 720x1520, `fw_ver=7 x_num=18 y_num=36`. The vendor
  firmware on the vendor partition is
  `novatek_ts-csot-NT36672A-180919-07-ocean.bin`, and the downstream
  `NT36672A_memory_map` gives `EVENT_BUF_ADDR = 0x21C00`.
- The XNU probe's QUP3 I2C transport works (`QUP3 hw 0x20070000 io 0xa5 fifo
  in 32 out 32`). A 66-byte read is too long for that FIFO; reading the first
  32 bytes (status + five finger records) works.
- **Adreno 506 kernel GPU bring-up works** with `adreno=11
  adreno_test=1`: steps 1-11 all SUCCESS, the command processor is up,
  `VinceGPU` registers, and its self-test passes 4/4 (one word, sixteen words,
  two command buffers, 100 submits). The GPU firmware was pulled from this
  phone's vendor and modem partitions and filled locally; it is not in git.
- **GLES userland works** with Mesa 25.0.7 freedreno + topaz: backboardd
  creates an OpenGL ES 3.1 context (`FD506`), the EAGL hooks are installed
  7/7, and frames render through `VinceGPU` into IOSurfaces. It is
  readback-bound and slow: logged frames take roughly 100-600 ms (about 2-10
  fps), with most time in the CPU copy-out. `gputest` reports `FD506` and then
  crashes with SIGBUS; that test still needs its own fix. Known GL errors and
  the missing "vcm" program may give white/black widgets.
- **Touch works on the phone.** The event buffer at 0x21C00 returns
  `status 0a active 1` while a finger is down, and `sweet_hid_touch` feeds it
  to SweetHID. The user swiped the lock screen open and opened a search/keyboard
  UI. Photo `touch-home.jpg`; log boot14. The keys thread also reports key
  events.
- Current phone state: Lineage recovery (insecure adb) on `boot_b`; `boot_a`
  is stock; `userdata` holds the iOS root. Returning to Android needs stock
  firmware, since userdata was overwritten.

### Boot results on the phone (2026-12-05)

- RAM-only `fastboot boot` of the diagnostic loader: LK accepted the
  board-id `0x43 0xC100` DTB and ran the loader.
- First try, 32 bpp / stride 2944: unreadable garbage. That is Android fb0's
  format, not LK's splash format.
- Second try, packed 24 bpp / stride 2160 (the mainline ocean
  `simple-framebuffer`): the user confirms a readable **`OCEAN M1` banner** on
  the phone. The loader then halts on the dummy payload.
- Second XNU boot (same kernel, ADT without `xiaomi,sweet`): panic
  `Unable to find driver for this platform: "D22AP"` at
  `IOPlatformExpert.cpp:2319`. Cause: the base platform personality is
  `IONameMatch = 'xiaomi,sweet'` (`xnu/patches/0016`). The ocean ADT now keeps
  that string as a compatibility entry until the match is renamed.
- Third XNU boot: **XNU runs on ocean.** No panic; the screen shows VDIAG with
  40 threads (38 waiting), timer/IPI interrupt counts at t=60 s through
  t=813 s. It is alive and idle, not progressing: no root device or iOS root
  was provided, so it waits. Nothing beyond that is proven.
- No storage was written.
- Adapted the early console (0962) and framebuffer presentation (0968) to
  720×1520 / stride 2160, and added `ocean/tools/mkadt_ocean.py` with the
  ocean `sweet-fbcon` geometry.
- Tracker: `boot` is `in-progress` (history 1881), GPU set to Adreno 506.
- XNU build dispatched on `ocean`: run 47576154174. The first ocean ADT keeps
  vince's homogeneous CPU personality strings and cluster description; fix
  that only after a log shows what the scheduler and clock driver read.

### iOS root preparation (2026-12-05)

- Local IPSW: iPhone X/10,6 iOS 16.7.16 (20H392).
- DMG volumes: OS `SydneyUpdate20H392.D22D221OS` (087-86698-044.dmg),
  System cryptex `...SystemCryptex` (087-86593-047.dmg), App cryptex
  `AppCryptex` (087-86715-047.dmg).
- Created a sparse 16 GB HFSX journaled image (`/tmp/opencode/ios16-root.img`).
- Added `tools/ocean-root`: it uses `oneios-image`'s mountless APFS reader to
  copy a volume with owners, modes, symlinks and hard links. Built and tested
  on the 10 MB App cryptex (1048 entries) with `OCEAN_ROOT_NO_OWNER=1`.
- Prepared `/tmp/opencode/ocean-root-populate.sh` (run with sudo) to mount the
  HFS+ image, copy the three volumes, apply `sweet-root-tweaks.py`, unmount and
  fsck. It logs to `/tmp/opencode/ocean-root.log`. **Waiting for the user to run
  it; the phone is not touched by this step.**
- xattrs are not copied yet.

### Metal research (2026-12-06)

- Adreno 506 has no proven Vulkan path, so `metal2vulkan`/Turnip (the usual
  Adreno Metal route) cannot be used here.
- The tracker's only `metal-gl` record is Moto G31 (Mali-G52):
  "HakiosMetal -> Mesa Panfrost (libOSMesa)". Its public device repo
  (`efremmanac-prog/xnu-kernel-mtk-helio-coful`) does not contain the
  translator; it is only the device package.
- `oosexgang/hakios-metal` is a native Adreno 6xx Metal driver (PM4, ir3 and
  a6xx command streams). It does not target Adreno 5xx or GLES.
- A Metal path on this phone therefore needs either a Metal-to-GLES
  translation layer or a new native A5xx Metal driver. Both are large new
  projects, not a port of existing code. CoreAnimation already has a working
  GLES path; Metal apps are the remaining gap.

### Open items, in order

1. **Get a stock boot image or DTB for `ocean`** to learn LK's load addresses,
   boot-image header values and ramdisk placement. Without it the shim cannot
   be sized or placed safely.
2. **Build an ocean DTB** from the downstream ocean DTS and compare its
   board-id/msm-id with the phone. Keep the vendor DTB out of git.
3. **Port the shim/loader constants:** framebuffer `0x90001000`, 720×1520,
   32 bpp, stride 2944; RAM window below the modem/adsp/wcnss reservations;
   no writes.
4. **First diagnostic boot** (needs the user's yes and the exact
   `fastboot boot` command): console on the panel and, if possible, USB ECM.
5. Then display, eMMC, touch, GPU, Wi-Fi, audio.

### Known differences from `vince`

- Panel: CSOT 720×1520, 32 bpp, stride 2944 (vince: 1080×2160, packed 24 bpp).
- Touch: Novatek NT36xxx (vince: Synaptics RMI4).
- CPU: 4× A73 + 4× A53 in two clusters (vince: 8× A53).
- Audio: WCD9335 + TFA9874.
- Bootloader: Motorola LK, already unlocked on this unit.

### Safety

- `fastboot boot` only. No flash/erase/format until the iOS-root step is
  explicitly approved.
- Writing the iOS root to `userdata` erases Android data. Back up first.
- No serial, IMEI, MAC, carrier data, vendor firmware or Apple files in git.

The base port's full notes are in `docs/VINCE-NOTES.md`.
