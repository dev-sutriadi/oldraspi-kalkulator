//! Conversion of RGB pixels to the format of the X11 display (16, 24 or 32 bits per pixel).

use std::error::Error;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ImageOrder;

#[derive(Clone, Copy)]
pub struct Out {
    pub depth: u8,
    bpp: u8,
    pad: u8,
    rmask: u32,
    gmask: u32,
    bmask: u32,
    msb_first: bool,
}

impl Out {
    pub fn detect(conn: &impl Connection, screen_num: usize) -> Result<Self, Box<dyn Error>> {
        let setup = conn.setup();
        let screen = setup.roots.get(screen_num).ok_or("X11 screen not found")?;
        let depth = screen.root_depth;
        let format = setup
            .pixmap_formats
            .iter()
            .find(|f| f.depth == depth)
            .ok_or("X11 pixmap format for root depth not found")?;
        let visual = screen
            .allowed_depths
            .iter()
            .flat_map(|d| d.visuals.iter())
            .find(|v| v.visual_id == screen.root_visual)
            .ok_or("X11 root visual not found")?;
        if !matches!(format.bits_per_pixel, 16 | 24 | 32) {
            return Err(format!(
                "Unsupported X11 pixel format: {} bpp",
                format.bits_per_pixel
            )
            .into());
        }
        Ok(Self {
            depth,
            bpp: format.bits_per_pixel,
            pad: format.scanline_pad,
            rmask: visual.red_mask,
            gmask: visual.green_mask,
            bmask: visual.blue_mask,
            msb_first: setup.image_byte_order == ImageOrder::MSB_FIRST,
        })
    }
    /// One colour as a pixel value of the display.
    pub fn pixel(&self, p: u32) -> u32 {
        Self::pack((p >> 16) & 255, self.rmask)
            | Self::pack((p >> 8) & 255, self.gmask)
            | Self::pack(p & 255, self.bmask)
    }
    fn pack(channel: u32, mask: u32) -> u32 {
        if mask == 0 {
            return 0;
        }
        let shift = mask.trailing_zeros();
        let bits = (mask >> shift).count_ones();
        let max = (1u32 << bits) - 1;
        (((channel * max + 127) / 255) << shift) & mask
    }
    pub fn row_bytes(&self, width: usize) -> usize {
        let bits = width * self.bpp as usize;
        let pad = (self.pad as usize).max(8);
        (bits + pad - 1) / pad * (pad / 8)
    }
    pub fn convert_row(&self, src: &[u32], out: &mut Vec<u8>) {
        let start = out.len();
        for &p in src {
            let v = self.pixel(p);
            match self.bpp {
                32 => {
                    let bytes = if self.msb_first {
                        v.to_be_bytes()
                    } else {
                        v.to_le_bytes()
                    };
                    out.extend_from_slice(&bytes);
                }
                24 => {
                    let b = if self.msb_first {
                        v.to_be_bytes()
                    } else {
                        v.to_le_bytes()
                    };
                    if self.msb_first {
                        out.extend_from_slice(&b[1..4]);
                    } else {
                        out.extend_from_slice(&b[..3]);
                    }
                }
                16 => {
                    let h = v as u16;
                    let bytes = if self.msb_first {
                        h.to_be_bytes()
                    } else {
                        h.to_le_bytes()
                    };
                    out.extend_from_slice(&bytes);
                }
                _ => unreachable!(),
            }
        }
        out.resize(start + self.row_bytes(src.len()), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::Out;

    #[test]
    fn converts_rgb_to_rgb565_little_endian() {
        let out = Out {
            depth: 16,
            bpp: 16,
            pad: 32,
            rmask: 0xf800,
            gmask: 0x07e0,
            bmask: 0x001f,
            msb_first: false,
        };
        let mut bytes = Vec::new();
        out.convert_row(&[0xff0000, 0x00ff00, 0x0000ff], &mut bytes);
        assert_eq!(&bytes[..6], &[0x00, 0xf8, 0xe0, 0x07, 0x1f, 0x00]);
        assert_eq!(bytes.len(), 8);
    }

    #[test]
    fn converts_rgb_to_rgb565_big_endian() {
        let out = Out {
            depth: 16,
            bpp: 16,
            pad: 32,
            rmask: 0xf800,
            gmask: 0x07e0,
            bmask: 0x001f,
            msb_first: true,
        };
        let mut bytes = Vec::new();
        out.convert_row(&[0xff0000], &mut bytes);
        assert_eq!(&bytes[..2], &[0xf8, 0x00]);
    }
}
