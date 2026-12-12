//! Mesh-only intake. Reads a verified local source without resolving textures or external links.
//! Metadata streams independently of the optional bounded geometry preview.
use crate::{
    Asset, Library, bad,
    disk::{regular, relative},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, BufRead, BufReader, Read, Seek},
    path::Path,
};
mod fbx;
mod ply;

/// XYZ position, XYZ flat normal, RGB vertex color. Positions are in original model coordinates.
pub type Vertex = [f32; 9];
type Point = [f32; 3];
const NEUTRAL: Point = [0.59, 0.65, 0.72];
const LIMIT: usize = 3_000_000;
const LINE: u64 = 1 << 20;

impl Library {
    /// Return triangle vertices for a checked mesh. This is a geometry preview, not a
    /// material renderer. Large sources remain inspectable without a partial preview.
    pub fn preview_vertices(&self, a: &Asset) -> io::Result<Vec<Vertex>> {
        let a = self.verify(&a.id)?;
        let path = if a.format == "tcraft" {
            self.embedded_mesh(&a)?
                .ok_or_else(|| bad("no self-contained embedded mesh"))?
        } else {
            self.path(&a)?
        };
        if regular(&path)?.metadata()?.len() > 96 << 20 {
            return Err(bad("mesh exceeds 96 MiB preview budget"));
        }
        let ext = if a.format == "tcraft" {
            path.extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
        } else {
            &a.format
        };
        let (_, vertices) = read(&path, ext, true)?;
        if vertices.is_empty() {
            return Err(bad("mesh has no renderable triangles"));
        }
        Ok(vertices)
    }
}

pub(crate) fn inspect(path: &Path, ext: &str) -> io::Result<Value> {
    Ok(read(path, ext, false)?.0)
}
fn read(path: &Path, ext: &str, render: bool) -> io::Result<(Value, Vec<Vertex>)> {
    let mut geometry = Geometry {
        render,
        ..Geometry::default()
    };
    let mut out = match ext {
        "obj" => obj(path, &mut geometry)?,
        "stl" => stl(path, &mut geometry)?,
        "ply" => ply::read(path, &mut geometry)?,
        "fbx" => fbx::read(path, &mut geometry)?,
        _ => return Err(bad("unsupported triangle data format")),
    };
    if geometry.vertices > 0 {
        out["vertices"] = json!(geometry.vertices);
        out["bounds"] = json!({"min":geometry.min,"max":geometry.max});
        out["colored_vertices"] = json!(geometry.colors);
        out["triangles"] = json!(geometry.triangles);
        out["polygons"] = json!(geometry.polygons);
    }
    Ok((out, geometry.output))
}

#[derive(Default)]
struct Geometry {
    min: Point,
    max: Point,
    vertices: u64,
    colors: u64,
    polygons: u64,
    triangles: u64,
    indexed: u64,
    points: Vec<(Point, Point)>,
    render: bool,
    output: Vec<Vertex>,
}
impl Geometry {
    fn bounds(&mut self, p: Point) -> io::Result<()> {
        if p.iter().any(|v| !v.is_finite()) {
            return Err(bad("invalid mesh coordinate"));
        }
        if self.vertices == 0 {
            self.min = p;
            self.max = p;
        } else {
            for (i, x) in p.into_iter().enumerate() {
                self.min[i] = self.min[i].min(x);
                self.max[i] = self.max[i].max(x);
            }
        }
        self.vertices += 1;
        Ok(())
    }
    fn point(&mut self, p: Point, c: Option<Point>) -> io::Result<()> {
        self.bounds(p)?;
        self.indexed += 1;
        if c.is_some() {
            self.colors += 1;
        }
        if self.render {
            if self.points.len() >= LIMIT {
                return Err(bad("too many indexed preview vertices"));
            }
            self.points.push((p, c.unwrap_or(NEUTRAL)));
        }
        Ok(())
    }
    fn index(&self, i: usize) -> io::Result<()> {
        if i as u64 >= self.indexed {
            return Err(bad("mesh vertex index out of range"));
        }
        Ok(())
    }
    fn emit(&mut self, v: [(Point, Point); 3]) -> io::Result<()> {
        if self.output.len() + 3 > LIMIT {
            return Err(bad("too many preview triangles"));
        }
        let [a, b, c] = v.map(|p| p.0.map(f64::from));
        let [x, y, z] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let [u, t, w] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [y * w - z * t, z * u - x * w, x * t - y * u];
        let length = normal.iter().map(|n| n * n).sum::<f64>().sqrt();
        let [nx, ny, nz] = if length > 0. {
            normal.map(|v| (v / length) as f32)
        } else {
            [0.; 3]
        };
        for ([x, y, z], [r, g, b]) in v {
            self.output.push([x, y, z, nx, ny, nz, r, g, b])
        }
        Ok(())
    }
    fn triangle(&mut self, a: usize, b: usize, c: usize) -> io::Result<()> {
        self.index(a)?;
        self.index(b)?;
        self.index(c)?;
        if self.render {
            self.emit([self.points[a], self.points[b], self.points[c]])?;
        }
        self.triangles += 1;
        Ok(())
    }
    fn facet(&mut self, points: [Point; 3]) -> io::Result<()> {
        for p in points {
            self.bounds(p)?;
        }
        self.triangles += 1;
        self.polygons += 1;
        if self.render {
            self.emit(points.map(|p| (p, NEUTRAL)))?
        }
        Ok(())
    }
}
/// Stream a polygon without retaining every index. Preview triangulation uses an ordered fan.
#[derive(Default)]
struct Polygon {
    first: usize,
    last: usize,
    count: usize,
}
impl Polygon {
    fn push(&mut self, index: usize, geometry: &mut Geometry) -> io::Result<()> {
        geometry.index(index)?;
        if self.count == 0 {
            self.first = index;
        }
        if self.count >= 2 {
            geometry.triangle(self.first, self.last, index)?;
        }
        self.last = index;
        self.count += 1;
        Ok(())
    }
    fn finish(self, g: &mut Geometry) -> io::Result<()> {
        if self.count < 3 {
            return Err(bad("mesh face has fewer than three vertices"));
        }
        g.polygons += 1;
        Ok(())
    }
}

fn line(reader: &mut impl BufRead, raw: &mut String) -> io::Result<usize> {
    raw.clear();
    let n = reader.take(LINE + 1).read_line(raw)?;
    if n as u64 > LINE {
        return Err(bad("mesh line exceeds 1 MiB"));
    }
    Ok(n)
}
fn xyz<'a>(v: &mut impl Iterator<Item = &'a str>) -> io::Result<Point> {
    let mut point = [0.; 3];
    for value in &mut point {
        *value = v
            .next()
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|s| s.is_finite())
            .ok_or_else(|| bad("invalid mesh vector"))?;
    }
    Ok(point)
}
fn obj_index(s: &str, count: u64) -> io::Result<usize> {
    let n = s.parse::<i64>().map_err(|_| bad("invalid OBJ index"))?;
    let i = if n < 0 {
        count.checked_sub(n.unsigned_abs())
    } else {
        (n as u64).checked_sub(1)
    };
    i.filter(|&i| i < count)
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(|| bad("OBJ index out of range"))
}
fn obj(path: &Path, g: &mut Geometry) -> io::Result<Value> {
    let mut input = BufReader::new(regular(path)?);
    let (mut uv, mut normals, mut objects, mut groups) = (0u64, 0u64, 0u64, 0u64);
    let mut materials = BTreeSet::new();
    let mut deps = BTreeSet::new();
    let mut unresolved = false;
    let mut raw = String::new();
    let mut bytes = 0usize;
    while line(&mut input, &mut raw)? > 0 {
        let text = raw
            .trim_start_matches('\u{feff}')
            .split('#')
            .next()
            .unwrap_or_default()
            .trim();
        let mut fields = text.split_whitespace();
        match fields.next() {
            Some("v") => {
                let p = xyz(&mut fields)?;
                let color = if fields.clone().count() == 3 {
                    let color = xyz(&mut fields)?;
                    Some(if color.iter().any(|v| *v > 1.) {
                        color.map(|v| (v / 255.).clamp(0., 1.))
                    } else {
                        color.map(|v| v.clamp(0., 1.))
                    })
                } else {
                    None
                };
                g.point(p, color)?;
            }
            Some("vn") => {
                xyz(&mut fields)?;
                normals += 1
            }
            Some("vt") => uv += 1,
            Some("g") => groups += 1,
            Some("o") => objects += 1,
            Some("f") => {
                let mut face = Polygon::default();
                for field in fields {
                    let mut values = field.split('/');
                    let position = obj_index(values.next().unwrap_or_default(), g.indexed)?;
                    if let Some(index) = values.next().filter(|s| !s.is_empty()) {
                        obj_index(index, uv)?;
                    }
                    if let Some(index) = values.next().filter(|s| !s.is_empty()) {
                        obj_index(index, normals)?;
                    }
                    if values.next().is_some() {
                        return Err(bad("invalid OBJ vertex reference"));
                    }
                    face.push(position, g)?;
                }
                face.finish(g)?;
            }
            Some("usemtl") => {
                let name = text[6..].trim();
                if materials.insert(name.to_string()) {
                    bytes += name.len();
                }
            }
            Some("mtllib") => {
                let name = text[6..]
                    .trim()
                    .strip_prefix("./")
                    .unwrap_or(text[6..].trim());
                if relative(name) {
                    if deps.insert(name.to_string()) {
                        bytes += name.len();
                    }
                } else {
                    unresolved = true;
                }
            }
            _ => {}
        }
        if bytes > 4 << 20 || materials.len() + deps.len() > 100_000 {
            return Err(bad("OBJ metadata exceeds inspection budget"));
        }
    }
    if g.vertices == 0 {
        return Err(bad("OBJ contains no positions"));
    }
    Ok(
        json!({"inspection":"Wavefront OBJ positions and face indices","objects":objects,"groups":groups,
        "normals":normals,"uv_coordinates":uv,"materials":materials.len(),
        "dependencies":deps,"unresolved_references":unresolved,"triangulation":"fan"}),
    )
}

fn stl(path: &Path, g: &mut Geometry) -> io::Result<Value> {
    let mut input = BufReader::new(regular(path)?);
    let bytes = input.get_ref().metadata()?.len();
    if bytes >= 84 {
        let mut header = [0; 84];
        input.read_exact(&mut header)?;
        let count = u32::from_le_bytes(header[80..84].try_into().unwrap());
        if u64::from(count) * 50 + 84 == bytes {
            for _ in 0..count {
                let mut facet = [0; 50];
                input.read_exact(&mut facet)?;
                let points = std::array::from_fn(|i| {
                    std::array::from_fn(|axis| {
                        let k = 12 + i * 12 + axis * 4;
                        f32::from_le_bytes(facet[k..k + 4].try_into().unwrap())
                    })
                });
                g.facet(points)?;
            }
            if count == 0 {
                return Err(bad("empty binary STL"));
            }
            return Ok(
                json!({"inspection":"binary STL facet records","encoding":"binary_little_endian","vertex_count_kind":"triangle corners","normals":count}),
            );
        }
        input.rewind()?;
    }
    let mut raw = String::new();
    let mut state = 0;
    let mut points = [[0.; 3]; 3];
    let mut count = 0;
    while line(&mut input, &mut raw)? > 0 {
        let mut fields = raw.split_whitespace();
        let Some(token) = fields.next() else { continue };
        match (state, token) {
            (0, "solid") => state = 1,
            (1, "facet") if fields.next() == Some("normal") => {
                xyz(&mut fields)?;
                state = 2;
            }
            (2, "outer") if fields.next() == Some("loop") => {
                count = 0;
                state = 3;
            }
            (3, "vertex") if count < 3 => {
                points[count] = xyz(&mut fields)?;
                count += 1;
            }
            (3, "endloop") if count == 3 => state = 4,
            (4, "endfacet") => {
                g.facet(points)?;
                state = 1;
            }
            (1, "endsolid") => state = 0,
            _ => return Err(bad("unexpected STL facet syntax")),
        }
    }
    if state != 0 || g.triangles == 0 {
        return Err(bad("incomplete or empty ASCII STL"));
    }
    Ok(
        json!({"inspection":"ASCII STL facets","encoding":"ascii","vertex_count_kind":"triangle corners","normals":g.triangles}),
    )
}
