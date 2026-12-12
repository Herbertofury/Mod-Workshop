//! Narrow ZIP intake. Inspect every entry and verify decompression before publication.
//! No shell, attribute replay, symlinks or recursive extraction.
use crate::{Asset, Library, bad, disk::*, model::extension};
use image::{ImageFormat, ImageReader};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashSet},
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use zip::ZipArchive;

const MAX_ENTRIES: usize = 16_384;
const MAX_UNPACKED: u64 = 8 << 30;
const MAX_SINGLE: u64 = 2 << 30;
const PREVIEW_BYTES: u64 = 96 << 20;

pub(crate) fn archive_format(format: &str) -> bool {
    matches!(
        format,
        "zip"
            | "mcpack"
            | "mcaddon"
            | "mrpack"
            | "jar"
            | "rar"
            | "7z"
            | "gz"
            | "tar"
            | "bz2"
            | "xz"
            | "iso"
            | "zst"
    )
}
pub(crate) fn supported(format: &str) -> bool {
    matches!(format, "zip" | "mcpack" | "mcaddon" | "mrpack")
}
pub(crate) fn active_content(format: &str) -> bool {
    matches!(
        format,
        "exe"
            | "dll"
            | "com"
            | "ps1"
            | "psm1"
            | "psd1"
            | "bat"
            | "cmd"
            | "msi"
            | "msix"
            | "reg"
            | "cpl"
            | "jar"
            | "class"
            | "scr"
            | "vbs"
            | "vbe"
            | "jse"
            | "js"
            | "mjs"
            | "cjs"
            | "py"
            | "pyw"
            | "pyc"
            | "rb"
            | "sh"
            | "bash"
            | "zsh"
            | "lua"
            | "ts4script"
            | "hta"
            | "url"
            | "lnk"
            | "scf"
            | "pif"
            | "desktop"
            | "application"
            | "gadget"
            | "chm"
            | "wsf"
            | "wsh"
            | "xll"
            | "docm"
            | "xlsm"
            | "html"
            | "htm"
            | "xhtml"
            | "shtml"
            | "mht"
            | "mhtml"
            | "dylib"
            | "so"
            | "app"
            | "deb"
            | "rpm"
            | "apk"
            | "appimage"
    )
}
pub(crate) fn image_format(format: &str) -> bool {
    matches!(
        format,
        "png" | "apng" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tga" | "hdr"
    )
}

/// zip 2.x keys records by name. Compare to the central directory count before that can hide a duplicate.
pub(crate) fn open(path: &Path) -> io::Result<ZipArchive<File>> {
    let mut file = regular(path)?;
    let len = file.metadata()?.len();
    let offset = len.saturating_sub(65535 + 22);
    file.seek(SeekFrom::Start(offset))?;
    let mut tail = Vec::new();
    (&mut file).take(65535 + 22).read_to_end(&mut tail)?;
    let pos = tail
        .windows(4)
        .enumerate()
        .rev()
        .find_map(|(i, s)| {
            (s == b"PK\x05\x06"
                && i + 22 <= tail.len()
                && i + 22 + u16::from_le_bytes([tail[i + 20], tail[i + 21]]) as usize == tail.len())
            .then_some(i)
        })
        .ok_or_else(|| bad("missing ZIP central directory"))?;
    let end = &tail[pos..];
    let entries = u16::from_le_bytes([end[10], end[11]]) as usize;
    let central_len = u32::from_le_bytes(end[12..16].try_into().unwrap()) as u64;
    let central_pos = u32::from_le_bytes(end[16..20].try_into().unwrap()) as u64;
    if end[4..8] != [0; 4]
        || end[8..10] != end[10..12]
        || entries > MAX_ENTRIES
        || central_len > 32 << 20
        || central_len + central_pos != offset + pos as u64
    {
        return Err(bad(
            "unsupported ZIP64, multi-disk, oversized or inconsistent archive",
        ));
    }
    file.rewind()?;
    let archive = ZipArchive::new(file).map_err(|e| bad(format!("cannot inspect archive: {e}")))?;
    if archive.len() != entries
        || archive.central_directory_start() != central_pos
        || archive.offset() != 0
    {
        return Err(bad("duplicate ZIP name or inconsistent directory"));
    }
    Ok(archive)
}

fn preview_rank(name: &str) -> u8 {
    let name = name.to_ascii_lowercase();
    if ["preview", "thumbnail", "render", "cover"]
        .iter()
        .any(|s| name.contains(s))
    {
        4
    } else if ["color", "albedo", "diffuse", "basecolor"]
        .iter()
        .any(|s| name.contains(s))
    {
        3
    } else if [
        "normal",
        "metalness",
        "roughness",
        "displacement",
        "height",
        "ao.",
    ]
    .iter()
    .any(|s| name.contains(s))
    {
        1
    } else {
        2
    }
}

fn suspicious_magic(bytes: &[u8]) -> bool {
    [
        b"MZ".as_slice(),
        b"\x7fELF",
        b"PK\x03\x04",
        b"Rar!\x1a\x07",
        b"7z\xbc\xaf\x27\x1c",
        b"#!",
    ]
    .iter()
    .any(|s| bytes.starts_with(s))
}

fn read_member(
    input: &mut impl Read,
    declared: u64,
    output: &mut impl io::Write,
) -> io::Result<workshop_core::vault::Object> {
    let mut first = vec![0u8; declared.min(8) as usize];
    input.read_exact(&mut first)?;
    if suspicious_magic(&first) {
        return Err(bad("nested archive or active member needs review"));
    }
    let data = first.as_slice().chain(input).take(declared + 1);
    let object = stream(data, output, |_| true)?;
    if object.bytes != declared {
        return Err(bad("archive entry exceeds declared size"));
    }
    Ok(object)
}

pub(crate) fn inspect(path: &Path) -> io::Result<Value> {
    inventory(path, false)
}

pub(crate) fn inventory(path: &Path, photocraft: bool) -> io::Result<Value> {
    let mut archive = open(path)?;
    let mut members = Vec::new();
    let mut names = HashSet::new();
    let mut files = HashSet::new();
    let mut parents = HashSet::new();
    let mut formats = BTreeSet::new();
    let mut total = 0u64;
    let mut preview: Option<(u8, String)> = None;
    let mut ranges = vec![];
    let central = archive.central_directory_start();
    for i in 0..archive.len() {
        let mut item = archive
            .by_index(i)
            .map_err(|e| bad(format!("unsupported ZIP member: {e}")))?;
        let directory = item.is_dir();
        let path = item
            .name()
            .strip_suffix('/')
            .unwrap_or(item.name())
            .to_owned();
        let key = path.to_lowercase();
        if item.is_symlink()
            || item.encrypted()
            || item
                .unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o040000 | 0o100000))
            || !relative(&path)
            || path.len() > 2048
            || !names.insert(key.clone())
            || path
                .split('/')
                .any(|s| s.eq_ignore_ascii_case(".modworkshop"))
            || (!directory && parents.contains(&key))
        {
            return Err(bad("unsafe ZIP member path, link, or filename collision"));
        }
        for (idx, _) in key.match_indices('/') {
            if files.contains(&key[..idx]) {
                return Err(bad("ZIP file conflicts with another member directory"));
            }
            parents.insert(key[..idx].to_owned());
        }
        let bytes = item.size();
        let packed = item.compressed_size();
        let end = item
            .data_start()
            .checked_add(packed)
            .ok_or_else(|| bad("ZIP range overflow"))?;
        if item.header_start() >= item.data_start() || end > central {
            return Err(bad("inconsistent ZIP data range"));
        }
        ranges.push((item.header_start(), end));
        if directory {
            if bytes != 0 {
                return Err(bad("ZIP directory contains a payload"));
            }
            members.push(json!({"path":path,"directory":true,"bytes":0}));
            continue;
        }
        files.insert(key);
        total = total
            .checked_add(bytes)
            .ok_or_else(|| bad("ZIP size overflow"))?;
        if bytes > MAX_SINGLE
            || total > MAX_UNPACKED
            || (bytes > 1 << 20 && bytes > packed.saturating_mul(500))
        {
            return Err(bad("archive exceeds safe expansion budget"));
        }
        let format = extension(&path);
        // PhotoCraft stores opaque Zstandard tiles. Accept only the recognized member
        // namespace in this document parser, never during general archive handling.
        let tile = photocraft
            && path
                .strip_prefix("tiles/")
                .and_then(|p| p.strip_suffix(".zst"))
                .is_some_and(hash_valid);
        if (archive_format(&format) && !tile) || active_content(&format) {
            return Err(bad(format!(
                "active or nested archive member needs manual review: {path}"
            )));
        }
        let digest = if tile {
            let mut magic = [0; 4];
            item.read_exact(&mut magic)?;
            if magic != [0x28, 0xb5, 0x2f, 0xfd] {
                return Err(bad("invalid PhotoCraft tile header"));
            }
            read_member(&mut magic.as_slice().chain(item), bytes, &mut io::sink())?
        } else {
            read_member(&mut item, bytes, &mut io::sink())?
        };
        if image_format(&format) && bytes <= PREVIEW_BYTES {
            let rank = preview_rank(&path);
            if preview.as_ref().is_none_or(|(score, _)| rank > *score) {
                preview = Some((rank, path.clone()));
            }
        }
        if !format.is_empty() {
            formats.insert(format.clone());
        }
        members.push(
            json!({"path":path,"directory":false,"bytes":bytes,"format":format,
            "compressed_bytes":packed,"sha256":digest.sha256}),
        );
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|p| p[0].1 > p[1].0) {
        return Err(bad("overlapping ZIP members"));
    }
    Ok(
        json!({"container":"zip","files":files.len(),"formats":formats,"members":members,
        "uncompressed_bytes":total,"preview":preview.map(|(_,name)|name)}),
    )
}

fn digest_for<'a>(a: &'a Asset, name: &str) -> io::Result<(&'a str, u64)> {
    let item = a.technical["members"]
        .as_array()
        .and_then(|items| items.iter().find(|v| v["path"] == name))
        .ok_or_else(|| bad("member missing from checked ZIP inventory"))?;
    Ok((
        item["sha256"]
            .as_str()
            .ok_or_else(|| bad("missing member digest"))?,
        item["bytes"]
            .as_u64()
            .ok_or_else(|| bad("missing member size"))?,
    ))
}

impl Library {
    /// Materialize a verified, read-only preview input for a self-contained mesh document.
    /// The expendable copy is derived from the project. No sibling paths are resolved.
    pub fn embedded_mesh(&self, a: &Asset) -> io::Result<Option<PathBuf>> {
        if a.format != "tcraft" || !self.visible(a) {
            return Ok(None);
        }
        let Some(name) = a.technical["embedded_mesh"].as_str() else {
            return Ok(None);
        };
        let ext = extension(name);
        if !matches!(ext.as_str(), "glb" | "obj" | "ply" | "stl" | "fbx" | "usdc")
            || name != format!("mesh.{ext}")
        {
            return Ok(None);
        }
        let (digest, size) = digest_for(a, name)?;
        if !hash_valid(digest) || size > PREVIEW_BYTES {
            return Err(bad("embedded mesh is outside the preview budget"));
        }
        let source = self.path(a)?;
        check_file(&source, &a.object())?;
        let dir = guarded_join(&self.meta, "previews")?;
        let target = guarded_join(&dir, &format!("{digest}.{ext}"))?;
        let object = workshop_core::vault::Object {
            sha256: digest.into(),
            bytes: size,
        };
        if target.try_exists()? && check_file(&target, &object).is_ok() {
            return Ok(Some(target));
        }
        let mut zip = open(&source)?;
        let mut item = zip
            .by_name(name)
            .map_err(|_| bad("embedded mesh not found"))?;
        let mut temp = NamedTempFile::new_in(&dir)?;
        if item.size() != size || read_member(&mut item, size, &mut temp)?.sha256 != digest {
            return Err(bad("embedded mesh changed"));
        }
        let metadata = crate::inspect::inspect(temp.path(), &ext)?;
        if metadata["inspection_error"].is_string()
            || metadata["unresolved_references"] == true
            || metadata["dependencies"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
        {
            return Err(bad("embedded mesh is malformed or needs additional files"));
        }
        temp.persist(&target).map_err(|e| e.error)?;
        Ok(Some(target))
    }

    /// Return the selected original image, or a bounded, expendable ZIP image derivative.
    pub fn preview_path(&self, a: &Asset) -> io::Result<Option<PathBuf>> {
        if !self.visible(a) {
            return Ok(None);
        }
        if image_format(&a.format) {
            let path = self.path(a)?;
            check_file(&path, &a.object())?;
            return Ok(Some(path));
        }
        if a.format == "blend" && a.technical["thumbnail"].is_object() {
            let a = self.verify(&a.id)?;
            let dir = guarded_join(&self.meta, "previews")?;
            let target = guarded_join(&dir, &format!("{}-blend.png", a.sha256))?;
            if !target.try_exists()? {
                let Some(rgba) = crate::inspect::blend::read(&self.path(&a)?, true)?.1 else {
                    return Ok(None);
                };
                let mut temp = NamedTempFile::new_in(&dir)?;
                let bounds = (rgba.width().min(720), rgba.height().min(720));
                image::DynamicImage::ImageRgba8(rgba)
                    .thumbnail(bounds.0, bounds.1)
                    .write_to(&mut temp, ImageFormat::Png)
                    .map_err(|e| bad(e.to_string()))?;
                temp.persist(&target).map_err(|e| e.error)?;
            }
            return Ok(Some(target));
        }
        if !supported(&a.format) && a.format != "pcraft" {
            return Ok(None);
        }
        let Some(name) = a.technical["preview"].as_str() else {
            return Ok(None);
        };
        let (digest, size) = digest_for(a, name)?;
        if !hash_valid(digest) || size > PREVIEW_BYTES || !image_format(&extension(name)) {
            return Err(bad("invalid preview member"));
        }
        let dir = guarded_join(&self.meta, "previews")?;
        let target = guarded_join(&dir, &format!("{digest}.png"))?;
        if target.try_exists()? {
            return Ok(Some(target));
        }
        let path = self.path(a)?;
        check_file(&path, &a.object())?;
        let mut archive = open(&path)?;
        let mut item = archive
            .by_name(name)
            .map_err(|e| bad(format!("preview not found: {e}")))?;
        let mut bytes = Vec::new();
        if item.size() != size || read_member(&mut item, size, &mut bytes)?.sha256 != digest {
            return Err(bad("preview member changed"));
        }
        let mut reader = ImageReader::new(io::Cursor::new(bytes)).with_guessed_format()?;
        if reader.format().is_none() {
            reader.set_format(
                ImageFormat::from_extension(extension(name))
                    .ok_or_else(|| bad("unknown preview format"))?,
            );
        }
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(256 << 20);
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        reader.limits(limits);
        let image = reader
            .decode()
            .map_err(|e| bad(format!("unsupported preview: {e}")))?;
        let mut temp = NamedTempFile::new_in(&dir)?;
        image
            .thumbnail(720, 720)
            .write_to(&mut temp, ImageFormat::Png)
            .map_err(|e| bad(e.to_string()))?;
        temp.persist(&target).map_err(|e| e.error)?;
        Ok(Some(target))
    }

    /// Explicit extraction of a checked ZIP into a new folder. No permissions or scripts are applied.
    pub fn extract(&self, id: &str, dest: &Path) -> io::Result<PathBuf> {
        let a = self.verify(id)?;
        if !supported(&a.format) {
            return Err(bad("select an inspected ZIP archive"));
        }
        let dest = self.fresh_destination(dest)?;
        let path = self.path(&a)?;
        if inspect(&path)? != a.technical {
            return Err(bad("archive inventory changed"));
        }
        let mut archive = open(&path)?;
        let staging = tempfile::Builder::new()
            .prefix(".mw-unpack-")
            .tempdir_in(parent(&dest)?)?;
        for i in 0..archive.len() {
            let mut item = archive.by_index(i).map_err(|e| bad(e.to_string()))?;
            let name = item.name().trim_end_matches('/');
            let target = guarded_join(staging.path(), name)?;
            if item.is_dir() {
                ensure_dir(&target)?;
                continue;
            }
            let (digest, size) = digest_for(&a, name)?;
            ensure_dir(parent(&target)?)?;
            let mut out = File::create_new(&target)?;
            if item.size() != size || read_member(&mut item, size, &mut out)?.sha256 != digest {
                return Err(bad("extracted file failed integrity check"));
            }
            out.sync_all()?;
        }
        check_file(&path, &a.object())?;
        fs::rename(staging.path(), &dest)?;
        Ok(dest)
    }
}
