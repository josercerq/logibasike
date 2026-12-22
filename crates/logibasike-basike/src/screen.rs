//! TFT screen (`240x135`) RGB565 Big-Endian encoder verified from `OemDrv.exe` (`0x4a1f90`).
//!
//! `OemDrv.exe` converts each pixel with:
//! `((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)` followed by `rol cx, 8` (big-endian).

use crate::protocol::ProtocolError;
use crate::{SCREEN_HEIGHT, SCREEN_WIDTH};

/// Byte length of one raw `240x135` RGB565 frame (`64,800` bytes).
pub const SCREEN_FRAME_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 2;

/// Encodes an RGBA8 or RGB8 pixel buffer into `RGB565` big-endian.
///
/// `bytes_per_pixel` must be `3` (RGB) or `4` (RGBA; alpha is ignored).
pub fn encode_rgb565_be(
    width: usize,
    height: usize,
    src: &[u8],
    bytes_per_pixel: usize,
) -> Result<Vec<u8>, ProtocolError> {
    if bytes_per_pixel != 3 && bytes_per_pixel != 4 {
        return Err(ProtocolError::Io(
            "bytes_per_pixel must be 3 or 4".to_string(),
        ));
    }
    let expected_src = width * height * bytes_per_pixel;
    if src.len() != expected_src {
        return Err(ProtocolError::InvalidFrameSize {
            expected: expected_src,
            actual: src.len(),
        });
    }
    let mut out = Vec::with_capacity(width * height * 2);
    for px in src.chunks_exact(bytes_per_pixel) {
        let r5 = u16::from(px[0] >> 3);
        let g6 = u16::from(px[1] >> 2);
        let b5 = u16::from(px[2] >> 3);
        let rgb565 = (r5 << 11) | (g6 << 5) | b5;
        out.extend_from_slice(&rgb565.to_be_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_pure_red_big_endian() {
        let out = encode_rgb565_be(1, 1, &[255, 0, 0], 3).unwrap();
        assert_eq!(out, vec![0xf8, 0x00]);
    }
}
