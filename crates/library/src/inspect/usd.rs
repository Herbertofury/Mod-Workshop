//! USD crate directory inspection and a bounded declaration scan of text layers.
//! No resolver, payload, reference or plugin is opened.
use crate::{
    bad,
    disk::{regular, relative},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

fn uint(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[..8].try_into().unwrap())
}
pub(super) fn inspect(path: &Path, format: &str) -> io::Result<Value> {
    let mut file = regular(path)?;
    let mut sig = [0; 8];
    file.read_exact(&mut sig)?;
    if &sig != b"PXR-USDC" {
        if format == "usdc" {
            return Err(bad("invalid USD crate signature"));
        }
        file.rewind()?;
        return text(BufReader::new(file));
    }
    if format == "usda" {
        return Err(bad("binary USD data in text layer"));
    }
    let mut header = [0; 16];
    file.read_exact(&mut header)?;
    let size = file.metadata()?.len();
    let toc = uint(&header[8..]);
    if toc < 88 || toc > size.saturating_sub(8) {
        return Err(bad("USD table offset is out of bounds"));
    }
    file.seek(SeekFrom::Start(toc))?;
    let mut num = [0; 8];
    file.read_exact(&mut num)?;
    let count = uint(&num);
    if !(1..=1024).contains(&count) || 32 * count > size - toc - 8 {
        return Err(bad("invalid USD table count"));
    }
    let mut ranges = vec![(toc, toc + 8 + 32 * count)];
    let mut sections = BTreeMap::new();
    let mut row = [0; 32];
    for _ in 0..count {
        file.read_exact(&mut row)?;
        let end = row[..16].iter().position(|&c| c == 0).unwrap_or(16);
        if end == 0 || !row[..end].iter().all(|c| c.is_ascii_graphic()) {
            return Err(bad("invalid USD section identifier"));
        }
        let name = String::from_utf8_lossy(&row[..end]).into_owned();
        let pos = uint(&row[16..]);
        let len = uint(&row[24..]);
        if pos < 88 || pos > size || len > size - pos || sections.insert(name, (pos, len)).is_some()
        {
            return Err(bad("invalid or repeated USD section"));
        }
        if len > 0 {
            ranges.push((pos, pos + len));
        }
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err(bad("overlapping USD sections"));
    }
    let mut out = json!({"inspection":"OpenUSD crate table of contents","encoding":"binary","version":format!("{}.{}.{}",header[0],header[1],header[2]),"sections":sections.keys().collect::<Vec<_>>(),"references_checked":false});
    if header[0] == 0 && header[1] >= 4 {
        for key in ["TOKENS", "STRINGS", "FIELDS", "FIELDSETS", "PATHS", "SPECS"] {
            if let Some(&(start, len)) = sections.get(key)
                && len >= 8
            {
                file.seek(SeekFrom::Start(start))?;
                file.read_exact(&mut num)?;
                out[key.to_ascii_lowercase()] = json!(uint(&num));
            }
        }
    }
    Ok(out)
}

fn text(reader: impl BufRead) -> io::Result<Value> {
    const MAX_LINE: u64 = 1 << 20;
    let mut input = reader.take(128 << 20);
    let mut declaration = BTreeMap::<&str, u64>::new();
    let mut dependencies = BTreeSet::new();
    let mut unresolved = false;
    let mut fields = json!({"inspection":"OpenUSD text declarations","encoding":"ASCII"});
    let mut line = String::new();
    let mut n = 0;
    loop {
        line.clear();
        let bytes = input.by_ref().take(MAX_LINE).read_line(&mut line)? as u64;
        if bytes == 0 {
            break;
        }
        if bytes == MAX_LINE && !line.ends_with('\n') {
            return Err(bad("USD text line exceeds inspection budget"));
        }
        let line = line.trim();
        if n == 0 {
            let version = line
                .strip_prefix("#usda ")
                .filter(|v| v.len() < 16)
                .ok_or_else(|| bad("missing USD text layer header"))?;
            fields["version"] = json!(version);
        } else if !line.starts_with('#') {
            if let Some(def) = line.strip_prefix("def ") {
                let name = match def.split_whitespace().next().unwrap_or_default() {
                    "Mesh" => "meshes",
                    "Xform" => "transforms",
                    "Material" => "materials",
                    "Camera" => "cameras",
                    "SkelRoot" => "rigs",
                    "SkelAnimation" => "animations",
                    "Skeleton" => "skeletons",
                    "Scope" => "scopes",
                    "Shader" => "shaders",
                    "PointInstancer" => "instancers",
                    "Points" => "point_clouds",
                    _ => "other_definitions",
                };
                *declaration.entry(name).or_default() += 1;
            }
            if let Some((key, value)) = line.split_once('=') {
                let value = value.trim().trim_matches('"');
                match key.trim() {
                    "upAxis" if matches!(value, "Y" | "Z") => fields["up_axis"] = json!(value),
                    "metersPerUnit" | "timeCodesPerSecond" | "startTimeCode" | "endTimeCode"
                    | "framesPerSecond" => {
                        if let Ok(v) = value.parse::<f64>()
                            && v.is_finite()
                        {
                            let key = match key.trim() {
                                "metersPerUnit" => "meters_per_unit",
                                "timeCodesPerSecond" => "time_codes_per_second",
                                "startTimeCode" => "start_time_code",
                                "endTimeCode" => "end_time_code",
                                _ => "fps",
                            };
                            fields[key] = json!(v);
                        }
                    }
                    _ => {}
                }
            }
            let mut parts = line.split('@').skip(1);
            while let Some(dep) = parts.next() {
                let dep = dep.strip_prefix("./").unwrap_or(dep);
                if parts.next().is_none()
                    || dependencies.len() >= 1024
                    || dep.len() > 512
                    || !relative(dep)
                    || dep.contains(['?', '#', '%'])
                {
                    unresolved = true;
                } else {
                    dependencies.insert(dep.to_owned());
                }
            }
        }
        n += 1;
    }
    for (name, count) in declaration {
        fields[name] = json!(count);
    }
    fields["complete"] = json!(input.limit() > 0);
    fields["dependencies"] = json!(dependencies);
    fields["unresolved_references"] = json!(unresolved || input.limit() == 0);
    Ok(fields)
}
