# ocean-root

Copy an APFS iOS volume into a directory, keeping owners, modes, symlinks and
hard links:

```sh
sudo ocean-root IMAGE VOLUME SRC DST
```

It uses `oneios-image`'s mountless APFS reader (the `oneios-image` crate from
[OneiOS](https://github.com/akshaynexus/OneiOS)). `DST` is normally a mounted
HFS+ image; run it as root so `chown`/`chmod` can be applied.

`OCEAN_ROOT_NO_OWNER=1` skips owners and modes for a non-root test copy.

This is a local bring-up helper, not part of the iOS runtime. It does not
handle xattrs yet; the HFS+ image is populated for the first boot without
them.
