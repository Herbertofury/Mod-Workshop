use super::*;

#[derive(Clone, Copy)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}
impl Scalar {
    fn parse(s: &str) -> io::Result<Self> {
        Ok(match s {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return Err(bad("unsupported PLY scalar")),
        })
    }
    fn divisor(self) -> f64 {
        match self {
            Self::U8 => 255.,
            Self::U16 => 65535.,
            _ => 1.,
        }
    }
}
struct Field {
    name: String,
    kind: Scalar,
    count: Option<Scalar>,
}
struct Group {
    name: String,
    count: u64,
    fields: Vec<Field>,
}

enum Row<'a> {
    Text(std::str::SplitWhitespace<'a>),
    Binary(&'a mut BufReader<std::fs::File>, bool),
}
impl Row<'_> {
    fn number(&mut self, kind: Scalar) -> io::Result<f64> {
        let n = match self {
            Self::Text(fields) => fields
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .ok_or_else(|| bad("invalid ASCII PLY field"))?,
            Self::Binary(reader, little) => {
                macro_rules! read {
                    ($type:ty) => {{
                        let mut b = [0u8; size_of::<$type>()];
                        reader.read_exact(&mut b)?;
                        if *little {
                            <$type>::from_le_bytes(b) as f64
                        } else {
                            <$type>::from_be_bytes(b) as f64
                        }
                    }};
                }
                match kind {
                    Scalar::I8 => read!(i8),
                    Scalar::U8 => read!(u8),
                    Scalar::I16 => read!(i16),
                    Scalar::U16 => read!(u16),
                    Scalar::I32 => read!(i32),
                    Scalar::U32 => read!(u32),
                    Scalar::F32 => read!(f32),
                    Scalar::F64 => read!(f64),
                }
            }
        };
        if !n.is_finite() {
            return Err(bad("nonfinite PLY scalar"));
        }
        Ok(n)
    }
    fn integer(&mut self, kind: Scalar) -> io::Result<usize> {
        let n = self.number(kind)?;
        if n < 0. || n.fract() != 0. || n > u32::MAX as f64 {
            return Err(bad("invalid PLY index or list size"));
        }
        Ok(n as usize)
    }
}
pub(super) fn read(path: &Path, g: &mut Geometry) -> io::Result<Value> {
    let mut reader = BufReader::new(regular(path)?);
    let bytes = reader.get_ref().metadata()?.len();
    let mut raw = String::new();
    line(&mut reader, &mut raw)?;
    if raw.trim() != "ply" {
        return Err(bad("invalid PLY header"));
    }
    let mut format = String::new();
    let mut groups: Vec<Group> = vec![];
    loop {
        if line(&mut reader, &mut raw)? == 0 || reader.stream_position()? > 1 << 18 {
            return Err(bad("incomplete or oversized PLY header"));
        }
        let fields = raw.split_whitespace().collect::<Vec<_>>();
        match fields.as_slice() {
            ["format", label, "1.0"] if format.is_empty() => format = label.to_string(),
            ["element", name, n] => {
                let count = n
                    .parse::<u64>()
                    .map_err(|_| bad("invalid PLY element count"))?;
                if count > bytes {
                    return Err(bad("inconsistent PLY element count"));
                }
                groups.push(Group {
                    name: name.to_string(),
                    count,
                    fields: vec![],
                });
            }
            ["property", kind, name] => groups
                .last_mut()
                .ok_or_else(|| bad("orphan PLY property"))?
                .fields
                .push(Field {
                    name: name.to_string(),
                    kind: Scalar::parse(kind)?,
                    count: None,
                }),
            ["property", "list", count, kind, name] => groups
                .last_mut()
                .ok_or_else(|| bad("orphan PLY property"))?
                .fields
                .push(Field {
                    name: name.to_string(),
                    kind: Scalar::parse(kind)?,
                    count: Some(Scalar::parse(count)?),
                }),
            ["end_header"] => break,
            ["comment" | "obj_info", ..] | [] => {}
            _ => return Err(bad("invalid PLY header field")),
        }
    }
    let little = match format.as_str() {
        "ascii" => None,
        "binary_little_endian" => Some(true),
        "binary_big_endian" => Some(false),
        _ => return Err(bad("unsupported PLY encoding")),
    };
    let vertex = groups
        .iter()
        .find(|r| r.name == "vertex")
        .ok_or_else(|| bad("missing PLY vertices"))?;
    let names = vertex
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .collect::<BTreeSet<_>>();
    if names.len() != vertex.fields.len() || !["x", "y", "z"].iter().all(|s| names.contains(s)) {
        return Err(bad("invalid PLY coordinates"));
    }
    let normals = ["nx", "ny", "nz"].iter().all(|s| names.contains(s));
    let uv = [["s", "t"], ["u", "v"], ["texture_u", "texture_v"]]
        .iter()
        .any(|v| v.iter().all(|s| names.contains(s)));
    for group in &groups {
        if group.fields.is_empty() {
            return Err(bad("PLY group has no properties"));
        }
        for _ in 0..group.count {
            let mut row = if let Some(le) = little {
                Row::Binary(&mut reader, le)
            } else {
                line(&mut reader, &mut raw)?;
                Row::Text(raw.split_whitespace())
            };
            let mut point = [0.; 3];
            let mut colors = [None; 3];
            let mut got_face = false;
            for prop in &group.fields {
                let name = prop.name.as_str();
                if let Some(kind) = prop.count {
                    let size = row.integer(kind)?;
                    if size as u64 > bytes {
                        return Err(bad("inconsistent PLY list length"));
                    }
                    if group.name == "face" && matches!(name, "vertex_indices" | "vertex_index") {
                        let mut face = Polygon::default();
                        for _ in 0..size {
                            face.push(row.integer(prop.kind)?, g)?;
                        }
                        face.finish(g)?;
                        got_face = true;
                    } else {
                        for _ in 0..size {
                            row.number(prop.kind)?;
                        }
                    }
                } else {
                    let value = row.number(prop.kind)?;
                    if group.name == "vertex" {
                        let channel = Some((value / prop.kind.divisor()).clamp(0., 1.) as f32);
                        match name {
                            "x" => point[0] = value as f32,
                            "y" => point[1] = value as f32,
                            "z" => point[2] = value as f32,
                            "red" | "r" | "diffuse_red" => colors[0] = channel,
                            "green" | "g" | "diffuse_green" => colors[1] = channel,
                            "blue" | "b" | "diffuse_blue" => colors[2] = channel,
                            _ => {}
                        }
                    }
                }
            }
            if let Row::Text(mut fields) = row
                && fields.next().is_some()
            {
                return Err(bad("unexpected ASCII PLY field"));
            }
            if group.name == "vertex" {
                let color = if let [Some(r), Some(g), Some(b)] = colors {
                    Some([r, g, b])
                } else {
                    None
                };
                g.point(point, color)?;
            }
            if group.name == "face" && !got_face {
                return Err(bad("missing PLY face indices"));
            }
        }
    }
    if g.vertices == 0 {
        return Err(bad("empty PLY"));
    }
    Ok(
        json!({"inspection":"PLY 1.0 elements and properties","encoding":format,"vertex_properties":names,
        "normals":if normals{g.vertices}else{0},"uv_coordinates":if uv{g.vertices}else{0},
        "point_cloud":g.triangles==0,"triangulation":"fan"}),
    )
}
