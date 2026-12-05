# Licensing

This repository is a combined work; there is no single license over all of it.

- **XNU and IOKit patches** are modifications of Apple's source and remain under
  the **Apple Public Source License 2.0** (APSL-2.0), like XNU itself.
- **Userland inherited from HackiOS / ios-sweet / ios-rebivincek** is **MIT**
  where those projects say so. Keep their copyright notices.
- **New code in this repository** (`tools/oceantool`, the ocean documentation) is
  **MIT**, unless a file says otherwise.
- **Hardware references** from Linux, LineageOS and other GPL projects are read
  as references. GPL code is not copied into this tree unless the destination
  file is GPL-compatible and the source is credited.
- **No Apple IPSW contents, Qualcomm firmware, device dumps or vendor blobs** are
  distributed here. The ports fetch them from the owner's own device or from
  Apple/Qualcomm sources at build time.

See `CREDITS.md`, `vince/NOTICE.md`, `REFS.md` and the notice in each imported
file for details.
