use mw_blend::{inspect, thumbnail};
use std::io::{self, Cursor, Write};

fn sample(header: &[u8], size: usize, big: bool) -> Vec<u8> {
    let mut file = header.to_vec();
    let word = |x: u32| {
        if big {
            x.to_be_bytes()
        } else {
            x.to_le_bytes()
        }
    };
    let mut block = vec![0; size];
    block[..4].copy_from_slice(b"TEST");
    let offset = if size == 32 {
        if big { 20 } else { 16 }
    } else {
        4
    };
    block[offset..offset + 4].copy_from_slice(&word(16));
    file.extend_from_slice(&block);
    file.extend(word(1));
    file.extend(word(2));
    file.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    file.extend(b"ENDB\0\0\0\0");
    file
}
#[test]
fn legacy_and_modern_endianness_and_orientation() -> io::Result<()> {
    for (header, size, big) in [
        (b"BLENDER_v275".as_slice(), 20, false),
        (b"BLENDER-V293", 24, true),
        (b"BLENDER17-01v0502", 32, false),
        (b"BLENDER17-01V0502", 32, true),
    ] {
        let file = sample(header, size, big);
        let picture = thumbnail(&file[..file.len() - 8])?;
        assert_eq!(picture.dimensions(), (1, 2));
        assert_eq!(picture.as_raw(), &[5, 6, 7, 8, 1, 2, 3, 4]);
        let metadata = inspect(Cursor::new(file), false)?.0;
        assert_eq!(metadata["complete"], true);
        assert_eq!(metadata["block_header_bytes"], size);
    }
    Ok(())
}
#[test]
fn compressed_test_blocks_use_the_same_decoder() -> io::Result<()> {
    let file = sample(b"BLENDER-v401", 24, false);
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(&file)?;
    let baseline = thumbnail(&file)?;
    for compressed in [encoder.finish()?, zstd::encode_all(file.as_slice(), 1)?] {
        assert_eq!(thumbnail(&compressed)?, baseline);
    }
    Ok(())
}
#[test]
fn invalid_prefix_and_oversized_claims_fail_without_external_reads() {
    let mut input = sample(b"BLENDER-v401", 24, false);
    for end in 0..input.len() - 8 {
        assert!(thumbnail(&input[..end]).is_err());
    }
    input[36..40].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(thumbnail(&input).is_err());
    input[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(thumbnail(&input).is_err());
}
