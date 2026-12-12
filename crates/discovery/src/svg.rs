//! Accept only self-contained, static vector artwork for direct delivery.
//! Validating the XML never invokes a browser, script or external renderer.
use crate::Result;
use roxmltree::{Document, ParsingOptions};
use std::{
    fs::File,
    io::{Read, Seek},
};

pub(super) const LIMIT: u64 = 24 << 20;

pub(super) fn check(file: &mut File) -> Result<()> {
    file.rewind().map_err(|e| e.to_string())?;
    let mut data = String::new();
    file.take(LIMIT + 1)
        .read_to_string(&mut data)
        .map_err(|_| "Expected UTF-8 vector art")?;
    validate(&data)
}

fn local_id(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|id| {
        !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_:-.".contains(&b))
    })
}

// Accept a single class and one hexadecimal fill. This covers the Free
// Music Archive favicon without exposing generic stylesheets or references.
fn plain_fill_rule(node: roxmltree::Node<'_, '_>) -> bool {
    if node.attributes().len() != 0 || node.children().count() != 1 {
        return false;
    }
    let Some((class, color)) = node.text().and_then(|text| {
        text.trim()
            .strip_prefix('.')?
            .strip_suffix('}')?
            .split_once("{fill:#")
    }) else {
        return false;
    };
    (1..=48).contains(&class.len())
        && class
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        && matches!(color.len(), 3 | 6)
        && color.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate(data: &str) -> Result<()> {
    if data.len() as u64 > LIMIT {
        return Err("Vector exceeds the inspection budget".into());
    }
    let doc = Document::parse_with_options(
        data,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 150_000,
            entity_resolver: None,
        },
    )
    .map_err(|_| "Unsupported SVG document")?;
    if doc.root_element().tag_name().name() != "svg" {
        return Err("Expected a static SVG root".into());
    }
    for node in doc.descendants() {
        if node.is_pi() {
            return Err("Processing instructions require manual review".into());
        }
        if !node.is_element() {
            continue;
        }
        if node.has_tag_name(("http://www.w3.org/2000/svg", "style")) && plain_fill_rule(node) {
            continue;
        }
        if node.ancestors().take(97).count() > 96
            || node.tag_name().namespace() != Some("http://www.w3.org/2000/svg")
            || !matches!(
                node.tag_name().name(),
                "svg"
                    | "g"
                    | "defs"
                    | "title"
                    | "desc"
                    | "path"
                    | "rect"
                    | "circle"
                    | "ellipse"
                    | "line"
                    | "polyline"
                    | "polygon"
                    | "filter"
                    | "linearGradient"
                    | "radialGradient"
                    | "stop"
                    | "clipPath"
                    | "mask"
                    | "feBlend"
                    | "feComposite"
                    | "feColorMatrix"
                    | "feFlood"
                    | "feOffset"
                    | "feGaussianBlur"
                    | "feMorphology"
                    | "feDropShadow"
                    | "feMerge"
                    | "feMergeNode"
                    | "feComponentTransfer"
                    | "feFuncA"
                    | "feFuncR"
                    | "feFuncG"
                    | "feFuncB"
            )
        {
            return Err(
                "Vector contains features requiring manual review. Select PNG instead".into(),
            );
        }
        for attr in node.attributes() {
            let key = attr.name().to_ascii_lowercase();
            let value = attr.value().trim();
            if key.starts_with("on")
                || key == "base"
                || (key == "href" && !local_id(value))
                || (key == "style"
                    && !matches!(
                        value.trim_end_matches(';'),
                        "mix-blend-mode:multiply"
                            | "mix-blend-mode:screen"
                            | "mix-blend-mode:overlay"
                            | "mix-blend-mode:soft-light"
                            | "mix-blend-mode:darken"
                            | "mix-blend-mode:lighten"
                            | "mix-blend-mode:color-burn"
                            | "isolation:isolate"
                    ))
                || value.contains(['\\', '@'])
                || value.contains("/*")
                || (value
                    .as_bytes()
                    .windows(3)
                    .any(|s| s.eq_ignore_ascii_case(b"url"))
                    && !value
                        .strip_prefix("url(")
                        .and_then(|s| s.strip_suffix(')'))
                        .is_some_and(local_id))
            {
                return Err(
                    "Vector contains an unsupported reference or style. Select PNG instead".into(),
                );
            }
        }
    }
    Ok(())
}

/// Render static vector art locally without reading external images or fonts.
/// Monochrome dark icons get a light neutral matte in the derivative only.
pub fn svg_preview(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() > 4 << 20 {
        return Err("Vector exceeds the preview budget".into());
    }
    let data = std::str::from_utf8(bytes).map_err(|_| "Expected UTF-8 vector art")?;
    validate(data)?;
    render(data, false)
}

/// Three exact website icons use features outside the asset import policy.
/// A new publisher revision requires a new review. The first two contain
/// small, embedded PNGs. The third includes an Inkscape editor note.
/// Strip the entire XML prologue before parsing, including a legacy DTD.
pub(super) fn site_preview(url: &str, bytes: &[u8]) -> Result<Vec<u8>> {
    use sha2::{Digest, Sha256};
    let (digest, pngs) = match url {
        "https://addon.devs.beer/favicon.svg" => (
            "7f3df34b7bd1b1650f3720270686b9a75a6c95d07f68b33e44280a75d5326172",
            true,
        ),
        "https://elitecreatures.com/images/elite_creatures_logo.svg" => (
            "8f34273f60c494b7c92a146a94ca728d016546792cc7ce5c978b2d3703309ec5",
            true,
        ),
        "https://velvetyne.fr/greve/css/images/favicon.svg" => (
            "25b94d0a669d8863c8ae9dc755ad22cdeffee2d62458b03a50e9aafb871cec94",
            false,
        ),
        _ => return svg_preview(bytes),
    };
    if bytes.len() > 128 << 10 || format!("{:x}", Sha256::digest(bytes)) != digest {
        return Err("Site vector changed since review".into());
    }
    let data = std::str::from_utf8(bytes).map_err(|_| "Expected a UTF-8 icon")?;
    let root = data.find("<svg ").ok_or("Missing SVG root")?;
    render(&data[root..], pngs)
}

fn render(data: &str, pinned_pngs: bool) -> Result<Vec<u8>> {
    use resvg::{
        tiny_skia::{Pixmap, Transform},
        usvg::{ImageHrefResolver, ImageKind, Options, Tree},
    };
    let options = Options {
        image_href_resolver: ImageHrefResolver {
            resolve_data: Box::new(move |mime, bytes, _| {
                if !pinned_pngs
                    || mime != "image/png"
                    || bytes.len() > 96 << 10
                    || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
                {
                    return None;
                }
                let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
                let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
                matches!((width, height), (152, 69) | (615, 615)).then_some(ImageKind::PNG(bytes))
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = Tree::from_str(data, &options).map_err(|_| "Could not render this static SVG")?;
    let width = tree.size().width();
    let height = tree.size().height();
    if !(0.01..=100_000.).contains(&width) || !(0.01..=100_000.).contains(&height) {
        return Err("Unsupported vector dimensions".into());
    }
    let scale = 360. / width.max(height);
    let mut canvas = Pixmap::new(
        (width * scale).ceil() as u32 + 24,
        (height * scale).ceil() as u32 + 24,
    )
    .ok_or("Could not allocate vector thumbnail")?;
    resvg::render(
        &tree,
        Transform::from_row(scale, 0., 0., scale, 12., 12.),
        &mut canvas.as_mut(),
    );
    let pixels = canvas.data_mut().as_chunks_mut::<4>().0;
    if !pixels.iter().any(|p| p[3] > 0) {
        return Err("This vector has no visible content".into());
    }
    if !pixels
        .iter()
        .any(|p| p[3] > 64 && p[0].max(p[1]).max(p[2]) > 72)
    {
        for pixel in pixels {
            let alpha = 255 - u16::from(pixel[3]);
            for i in 0..3 {
                pixel[i] = pixel[i].saturating_add((alpha * [216, 224, 230][i] / 255) as u8);
            }
            pixel[3] = 255;
        }
    }
    canvas.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_static_vectors() {
        let static_art = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="a"/></defs><rect fill="url(#a)" width="3" height="3"/></svg>"##;
        assert!(validate(static_art).is_ok());
        assert!(
            validate(
                r#"<svg xmlns="http://www.w3.org/2000/svg"><style>.text-1{fill:#fff}</style></svg>"#
            )
            .is_ok()
        );
        let icon=br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><circle cx="5" cy="5" r="4"/></svg>"#;
        assert!(svg_preview(icon).unwrap().starts_with(b"\x89PNG"));
        assert!(site_preview("https://addon.devs.beer/favicon.svg", icon).is_err());
        for part in [
            r#"<script/>"#,
            r#"<rect onload="unused"/>"#,
            r#"<image href="https://example.com/img"/>"#,
            r#"<image href="data:image/png;base64,AA=="/>"#,
            r#"<rect fill="url(https://example.com/art)"/>"#,
            r#"<foreignObject/>"#,
            r#"<style>.text{fill:#fff}@import 'remote';</style>"#,
            r#"<style>.text{fill:#fff}.other{fill:#333}</style>"#,
            r#"<style>.text{fill:#fff}<!-- hidden -->@import 'remote'</style>"#,
            r#"<?xml-stylesheet href="https://example.com/css"?>"#,
        ] {
            assert!(
                validate(&format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg">{part}</svg>"#
                ))
                .is_err()
            );
        }
    }
}
