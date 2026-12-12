//! Paths supplied by manifests, download metadata, and ZIPs are untrusted.
use crate::{Asset, bad};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;
use workshop_core::vault::Object;

pub(crate) fn checksum(input: &[u8]) -> String {
    format!("{:x}", Sha256::digest(input))
}
pub(crate) fn hash_valid(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(crate) fn safe_text(value: &str) -> bool {
    !value
        .chars()
        .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
pub(crate) fn filename(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || !safe_text(name)
        || name.encode_utf16().count() > 255
        || name.contains(['\\', '/', ':', '<', '>', '|', '*', '?', '"'])
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) {
        return false;
    }
    !["COM", "LPT"].iter().any(|s| {
        stem.strip_prefix(s).is_some_and(|tail| {
            matches!(
                tail,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}
pub(crate) fn relative(path: &str) -> bool {
    path.split('/').all(filename)
}

pub(crate) fn check_link(m: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    m.file_type().is_symlink()
}

pub(crate) fn no_links(path: &Path) -> io::Result<()> {
    let mut current = PathBuf::new();
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(bad("parent components are not permitted"));
        }
        current.push(component);
        if matches!(component, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(m) if check_link(&m) => {
                return Err(bad(
                    "symlink or reparse path is outside the selected library scope",
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(crate) fn ensure_dir(path: &Path) -> io::Result<()> {
    no_links(path)?;
    fs::create_dir_all(path)?;
    no_links(path)
}

pub(crate) fn regular(path: &Path) -> io::Result<File> {
    no_links(path)?;
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(bad("expected a regular file"));
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(bad("expected a regular file"));
    }
    Ok(file)
}

pub(crate) fn clean_root(path: &Path) -> io::Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(bad("select a library folder"));
    }
    let path = std::path::absolute(path)?;
    no_links(&path)?;
    // Avoid exposing a platform-specific verbatim prefix to consumers (notably Explorer).
    #[cfg(windows)]
    if matches!(path.components().next(),Some(Component::Prefix(prefix))
        if !matches!(prefix.kind(),std::path::Prefix::Disk(_)|std::path::Prefix::UNC(_,_)|std::path::Prefix::VerbatimDisk(_)|std::path::Prefix::VerbatimUNC(_,_)))
    {
        return Err(bad("unsupported path prefix"));
    }
    Ok(path)
}

pub(crate) fn as_string(path: &Path) -> io::Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| bad("non-UTF-8 path cannot be represented in the portable manifest"))
}

pub(crate) fn guarded_join(root: &Path, child: &str) -> io::Result<PathBuf> {
    if !relative(child) {
        return Err(bad("unsafe path component"));
    }
    let out = root.join(child);
    no_links(&out)?;
    Ok(out)
}

pub(crate) fn parent(path: &Path) -> io::Result<&Path> {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| bad("missing parent directory"))
}

pub(crate) fn stream(
    mut input: impl Read,
    mut output: impl Write,
    mut progress: impl FnMut(u64) -> bool,
) -> io::Result<Object> {
    let mut digest = Sha256::new();
    let mut buf = vec![0u8; 128 * 1024];
    let mut bytes = 0;
    loop {
        if !progress(bytes) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "operation cancelled",
            ));
        }
        let count = input.read(&mut buf)?;
        if count == 0 {
            break;
        }
        digest.update(&buf[..count]);
        output.write_all(&buf[..count])?;
        bytes += count as u64;
    }
    Ok(Object {
        sha256: format!("{:x}", digest.finalize()),
        bytes,
    })
}

pub(crate) fn check_file(path: &Path, expected: &Object) -> io::Result<()> {
    let file = regular(path)?;
    if file.metadata()?.len() != expected.bytes || stream(file, io::sink(), |_| true)? != *expected
    {
        return Err(bad(format!(
            "{} failed SHA-256 verification",
            path.file_name().unwrap_or_default().to_string_lossy()
        )));
    }
    Ok(())
}

pub(crate) fn check_bundle(path: &Path, asset: &Asset) -> io::Result<()> {
    check_file(path, &asset.object())?;
    for dep in &asset.dependencies {
        check_file(
            &guarded_join(parent(path)?, &dep.path)?,
            &Object {
                sha256: dep.sha256.clone(),
                bytes: dep.bytes,
            },
        )?;
    }
    Ok(())
}

/// Publish only verified bytes from the read handle, without clobbering the destination.
pub(crate) fn restore_file(path: &Path, expected: &Object, dest: &Path) -> io::Result<()> {
    no_links(dest)?;
    let file = regular(path)?;
    let mut tmp = NamedTempFile::new_in(parent(dest)?)?;
    if stream(file, &mut tmp, |_| true)? != *expected {
        return Err(bad("source changed or is corrupt"));
    }
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(dest).map_err(|e| e.error)?;
    Ok(())
}

pub(crate) fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    no_links(path)?;
    let mut tmp = NamedTempFile::new_in(parent(path)?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

pub(crate) fn load(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let file = regular(path)?;
    if file.metadata()?.len() > max {
        return Err(bad("file exceeds metadata budget"));
    }
    let mut data = vec![];
    file.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(bad("file grew beyond metadata budget"));
    }
    Ok(data)
}
