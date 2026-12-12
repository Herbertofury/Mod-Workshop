//! Blender metadata and embedded TEST images use the same bounded reader as discovery.
use crate::disk::regular;
use image::RgbaImage;
use serde_json::Value;
use std::{io, path::Path};

pub(crate) fn read(path: &Path, pixels: bool) -> io::Result<(Value, Option<RgbaImage>)> {
    mw_blend::inspect(regular(path)?, pixels)
}
