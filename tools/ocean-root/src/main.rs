//! Copy an APFS volume into a directory, keeping owners, modes and hard links.
//!
//!   ocean-root IMAGE VOLUME SRC DST
//!
//! Run as root when DST is a mounted HFS+ image. This is a local bring-up
//! helper built on oneios-image's mountless APFS reader; it is not shipped.

use oneios_image::apfs::{ApfsTree, Container, Pick};
use std::collections::HashMap;
use std::ffi::{CString, OsStr};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

const S_IFMT: u32 = 0o170000;
const S_IFDIR: u32 = 0o040000;
const S_IFREG: u32 = 0o100000;
const S_IFLNK: u32 = 0o120000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!("usage: ocean-root IMAGE VOLUME SRC DST");
        std::process::exit(2);
    }
    if let Err(e) = run(&args[1], &args[2], &args[3], &args[4]) {
        eprintln!("ocean-root: {e}");
        std::process::exit(1);
    }
}

fn run(image: &str, volume: &str, src: &str, dst: &str) -> R<()> {
    let mut container = Container::open(image, Pick::Newest).map_err(|e| e.to_string())?;
    let (_, tree) = container.volume_named(Some(volume)).map_err(|e| e.to_string())?;
    let root = tree.find(src).map_err(|e| e.to_string())?.ok_or_else(|| format!("{image}: no /{src}"))?;
    let mut links = HashMap::new();
    let mut count = 0u64;
    // A non-root test copy: read and write the data, skip the owners it cannot set.
    let owners = std::env::var_os("OCEAN_ROOT_NO_OWNER").is_none();
    walk(&tree, root, Path::new(dst), &mut links, &mut count, owners)?;
    eprintln!("ocean-root: {count} entries");
    Ok(())
}

fn walk(tree: &ApfsTree, oid: u64, dst: &Path, links: &mut HashMap<u64, PathBuf>, count: &mut u64, owners: bool) -> R<()> {
    let st = tree.stat(oid).map_err(|e| e.to_string())?;
    *count += 1;
    if *count % 5000 == 0 {
        eprintln!("ocean-root: {count} entries, {}", dst.display());
    }
    let mode = st.mode as u32;
    match mode & S_IFMT {
        S_IFDIR => {
            fs::create_dir_all(dst).map_err(|e| format!("{}: {e}", dst.display()))?;
            for e in tree.list(oid).map_err(|e| e.to_string())? {
                if e.name == "." || e.name == ".." || e.name.contains('/') {
                    return Err(format!("{}: bad name {:?}", dst.display(), e.name));
                }
                walk(tree, e.id, &dst.join(&e.name), links, count, owners)?;
            }
            if owners {
                set_meta(dst, &st, false)?;
            }
        }
        S_IFREG => {
            if let Some(first) = links.get(&st.id) {
                fs::hard_link(first, dst).map_err(|e| format!("{} -> {}: {e}", dst.display(), first.display()))?;
            } else {
                let data = tree.read_file(oid).map_err(|e| e.to_string())?;
                fs::write(dst, &data).map_err(|e| format!("{}: {e}", dst.display()))?;
                links.insert(st.id, dst.to_path_buf());
                if owners {
                    set_meta(dst, &st, false)?;
                }
            }
        }
        S_IFLNK => {
            let Some(target) = tree.xattr(oid, "com.apple.fs.symlink").map_err(|e| e.to_string())? else {
                eprintln!("ocean-root: {}: symlink without a target, skipped", dst.display());
                return Ok(());
            };
            let end = target.iter().position(|b| *b == 0).unwrap_or(target.len());
            let target = OsStr::from_bytes(&target[..end]);
            symlink(target, dst).map_err(|e| format!("{}: {e}", dst.display()))?;
            if owners {
                set_meta(dst, &st, true)?;
            }
        }
        _ => eprintln!("ocean-root: {}: special file mode {mode:o}, skipped", dst.display()),
    }
    Ok(())
}

fn set_meta(path: &Path, st: &oneios_image::apfs::Stat, link: bool) -> R<()> {
    let c = CString::new(path.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let chown = if link { libc::lchown } else { libc::chown };
    // chown first: it clears setuid/setgid, which chmod then restores.
    if unsafe { chown(c.as_ptr(), st.uid, st.gid) } != 0 {
        return Err(format!("{}: chown {}:{}: {}", path.display(), st.uid, st.gid, std::io::Error::last_os_error()));
    }
    if !link && unsafe { libc::chmod(c.as_ptr(), (st.mode & 0o7777) as libc::mode_t) } != 0 {
        return Err(format!("{}: chmod {:o}: {}", path.display(), st.mode & 0o7777, std::io::Error::last_os_error()));
    }
    Ok(())
}
