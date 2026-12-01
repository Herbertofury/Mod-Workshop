//! Adapted from Sims4Foundry Alpha11 `crates/studio-core/src/lib.rs` (MIT crate metadata).
//! Source: aa011d208d65dca1ad38bd83302fa05364e51800. No game assets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub fn overlap_area(a: Rect, b: Rect) -> f32 {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    w.max(0.0) * h.max(0.0)
}
/// FNV-1a, not the Sims-specific FNV-1 variant. Never use this as a content integrity digest.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}
pub fn read_u32_le(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset.checked_add(4)?)?.try_into().ok()?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn overlap() { assert_eq!(overlap_area(Rect{x:0.,y:0.,w:10.,h:10.},Rect{x:5.,y:5.,w:10.,h:10.}),25.); }
    #[test] fn hash() { assert_eq!(fnv1a64(b"hello"),0xa430d84680aabd0b); }
    #[test] fn offset_overflow() { assert_eq!(read_u32_le(&[1,2,3,4],usize::MAX),None); assert_eq!(read_u32_le(&[1,2,3,4],0),Some(0x04030201)); }
}
