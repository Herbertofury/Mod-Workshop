//! Geometry-only FBX reader. No embedded application data or linked files are opened.
use super::*;
use flate2::read::ZlibDecoder;
use std::io::SeekFrom;

const MAGIC: &[u8] = b"Kaydara FBX Binary  \0\x1a\0";
const MAX_ARRAY: u64 = 64 << 20;

#[derive(Default)]
struct Counts {
    meshes: u64,
    materials: u64,
    models: u64,
    clips: u64,
    deformers: u64,
    uv_sets: u64,
    normals: u64,
}
impl Counts {
    fn visit(&mut self, label: &str, g: &mut Geometry) {
        match label {
            "Geometry" => {
                self.meshes += 1;
                g.points.clear();
                g.indexed = 0;
            }
            "Material" => self.materials += 1,
            "Model" => self.models += 1,
            "AnimationStack" => self.clips += 1,
            "Deformer" => self.deformers += 1,
            "LayerElementUV" => self.uv_sets += 1,
            "LayerElementNormal" => self.normals += 1,
            _ => {}
        }
    }
    fn result(&self, version: u32, encoding: &str) -> Value {
        json!({"inspection":"FBX mesh arrays and object counts","encoding":encoding,"fbx_version":version,
            "meshes":self.meshes,"materials":self.materials,"nodes":self.models,"animations":self.clips,
            "deformers":self.deformers,"uv_sets":self.uv_sets,"normal_layers":self.normals,
            "space":"local geometry, no object transforms or skinning","triangulation":"fan"})
    }
}
fn read_int(reader: &mut impl Read, wide: bool) -> io::Result<u64> {
    let mut bytes = [0; 8];
    reader.read_exact(&mut bytes[..if wide { 8 } else { 4 }])?;
    Ok(u64::from_le_bytes(bytes))
}
fn polygons(g: &mut Geometry, indices: impl Iterator<Item = io::Result<i32>>) -> io::Result<()> {
    let mut face = Polygon::default();
    for v in indices {
        let i = v?;
        face.push(if i < 0 { !i } else { i } as usize, g)?;
        if i < 0 {
            face.finish(g)?;
            face = Polygon::default();
        }
    }
    if face.count != 0 {
        return Err(bad("unterminated FBX polygon"));
    }
    Ok(())
}
fn array(input: &mut impl Read, length: u64, vertices: bool, g: &mut Geometry) -> io::Result<()> {
    if length < 13 {
        return Err(bad("short FBX array"));
    }
    let mut tag = [0];
    input.read_exact(&mut tag)?;
    let size = match (vertices, tag[0]) {
        (true, b'd') => 8,
        (true, b'f') | (false, b'i') => 4,
        _ => return Err(bad("unsupported FBX array type")),
    };
    let count = read_int(input, false)?;
    let codec = read_int(input, false)?;
    let packed = read_int(input, false)?;
    let expanded = count * size;
    if expanded > MAX_ARRAY || packed + 13 != length || packed > MAX_ARRAY {
        return Err(bad("FBX mesh array exceeds inspection budget"));
    }
    let mut bytes = Vec::with_capacity(expanded as usize);
    match codec {
        0 if packed == expanded => input.take(packed).read_to_end(&mut bytes)?,
        1 => ZlibDecoder::new(input.take(packed))
            .take(expanded + 1)
            .read_to_end(&mut bytes)?,
        _ => return Err(bad("invalid FBX array encoding")),
    };
    if bytes.len() as u64 != expanded {
        return Err(bad("unexpected FBX array length"));
    }
    if vertices {
        if !count.is_multiple_of(3) {
            return Err(bad("invalid FBX vertex count"));
        }
        for p in bytes.chunks_exact(3 * size as usize) {
            let point = std::array::from_fn(|axis| {
                if size == 8 {
                    f64::from_le_bytes(p[axis * 8..axis * 8 + 8].try_into().unwrap()) as f32
                } else {
                    f32::from_le_bytes(p[axis * 4..axis * 4 + 4].try_into().unwrap())
                }
            });
            g.point(point, None)?;
        }
    } else {
        polygons(
            g,
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| Ok(i32::from_le_bytes(*b))),
        )?;
    }
    Ok(())
}

pub(super) fn read(path: &Path, g: &mut Geometry) -> io::Result<Value> {
    let mut reader = BufReader::new(regular(path)?);
    let mut magic = [0; 23];
    reader.read_exact(&mut magic)?;
    if magic != MAGIC {
        return ascii(path, g);
    }
    let version = read_int(&mut reader, false)? as u32;
    let wide = version >= 7500;
    let header = if wide { 25 } else { 13 };
    let mut bounds = vec![reader.get_ref().metadata()?.len()];
    let mut counts = Counts::default();
    let mut visited = 0;
    while let Some(&limit) = bounds.last() {
        let raw = reader.stream_position()?;
        if raw == limit {
            bounds.pop();
            continue;
        }
        if raw + header > limit || bounds.len() > 128 || visited > 2_000_000 {
            return Err(bad("invalid or excessive FBX node hierarchy"));
        }
        let end = read_int(&mut reader, wide)?;
        let props = read_int(&mut reader, wide)?;
        let bytes = read_int(&mut reader, wide)?;
        let mut length = [0];
        reader.read_exact(&mut length)?;
        if end == 0 && props == 0 && bytes == 0 && length[0] == 0 {
            if bounds.len() == 1 {
                break;
            }
            if raw + header != limit {
                return Err(bad("misaligned FBX terminator"));
            }
            bounds.pop();
            continue;
        }
        let properties = raw + header + u64::from(length[0]);
        if end > limit || end < properties || bytes > end - properties {
            return Err(bad("invalid FBX record bounds"));
        }
        let mut name = [0; 255];
        let label = &mut name[..length[0] as usize];
        reader.read_exact(label)?;
        let label = std::str::from_utf8(label).unwrap_or_default();
        counts.visit(label, g);
        if matches!(label, "Vertices" | "PolygonVertexIndex") && props == 1 && counts.meshes > 0 {
            array(&mut reader, bytes, label == "Vertices", g)?;
        }
        reader.seek(SeekFrom::Start(properties + bytes))?;
        if properties + bytes != end {
            bounds.push(end);
        }
        visited += 1;
    }
    if visited == 0 {
        return Err(bad("empty binary FBX"));
    }
    Ok(counts.result(version, "binary"))
}
fn ascii(path: &Path, g: &mut Geometry) -> io::Result<Value> {
    let data = crate::disk::load(path, 32 << 20)?;
    let text = std::str::from_utf8(&data).map_err(|_| bad("unsupported FBX encoding"))?;
    if !text.contains("FBXHeaderExtension:") {
        return Err(bad("unrecognized ASCII FBX"));
    }
    let mut counts = Counts::default();
    let mut version = 0;
    let mut offset = 0;
    while offset < text.len() {
        let raw = &text[offset..];
        let line = raw.split_once('\n').map(|(a, _)| a).unwrap_or(raw);
        offset += line.len() + 1;
        let Some((key, value)) = line.trim_start().split_once(':') else {
            continue;
        };
        counts.visit(key, g);
        if key == "FBXVersion" {
            version = value
                .trim()
                .parse()
                .map_err(|_| bad("invalid FBX version"))?;
        }
        if !matches!(key, "Vertices" | "PolygonVertexIndex") || counts.meshes == 0 {
            continue;
        }
        let (chunk, rest) = raw
            .split_once('}')
            .ok_or_else(|| bad("incomplete ASCII FBX array"))?;
        offset = text.len() - rest.len();
        let values = chunk
            .split_once("a:")
            .ok_or_else(|| bad("missing FBX array"))?
            .1;
        let parts = values.split(',').map(str::trim).filter(|x| !x.is_empty());
        if key == "Vertices" {
            let mut fields = parts.peekable();
            while fields.peek().is_some() {
                g.point(xyz(&mut fields)?, None)?;
            }
        } else {
            polygons(
                g,
                parts.map(|v| {
                    v.parse::<i32>()
                        .map_err(|_| bad("invalid FBX polygon index"))
                }),
            )?;
        }
    }
    if version == 0 {
        return Err(bad("missing FBX version"));
    }
    Ok(counts.result(version, "ascii"))
}
