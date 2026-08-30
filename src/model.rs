//! Device-independent display memory and pixel-format types.

use std::collections::VecDeque;

use thiserror::Error;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Rgb888 {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Rgb888 {
    pub const BLACK: Self = Self::new(0, 0, 0);

    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub const fn inverted(self) -> Self {
        Self::new(255 - self.red, 255 - self.green, 255 - self.blue)
    }

    pub const fn idle_quantized(self) -> Self {
        Self::new(
            if self.red >= 128 { 255 } else { 0 },
            if self.green >= 128 { 255 } else { 0 },
            if self.blue >= 128 { 255 } else { 0 },
        )
    }

    pub const fn swap_red_blue(self) -> Self {
        Self::new(self.blue, self.green, self.red)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameSnapshot {
    pub width: u16,
    pub height: u16,
    /// Row-major RGB888 pixels, suitable for uploading to an SDL RGB24 texture.
    pub pixels: Vec<Rgb888>,
    /// GRAM write generation. Display-mode changes do not increment it.
    pub generation: u64,
    /// Active controller scan rate. SDL presentation is paced from this value.
    pub refresh_rate_millihz: u32,
}

impl FrameSnapshot {
    pub fn write_rgb_bytes(&self, output: &mut Vec<u8>) {
        output.clear();
        output.reserve(self.pixels.len() * 3);
        for pixel in &self.pixels {
            output.extend([pixel.red, pixel.green, pixel.blue]);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressWindow {
    pub column_start: u16,
    pub column_end: u16,
    pub row_start: u16,
    pub row_end: u16,
}

impl AddressWindow {
    pub const fn full(width: u16, height: u16) -> Self {
        Self {
            column_start: 0,
            column_end: width.saturating_sub(1),
            row_start: 0,
            row_end: height.saturating_sub(1),
        }
    }

    pub const fn contains(self, column: u16, row: u16) -> bool {
        column >= self.column_start
            && column <= self.column_end
            && row >= self.row_start
            && row <= self.row_end
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Madctl(pub u8);

impl Madctl {
    pub const MY: u8 = 0x80;
    pub const MX: u8 = 0x40;
    pub const MV: u8 = 0x20;
    pub const ML: u8 = 0x10;
    pub const BGR: u8 = 0x08;
    pub const MH: u8 = 0x04;

    pub const fn row_order_reversed(self) -> bool {
        self.0 & Self::MY != 0
    }

    pub const fn column_order_reversed(self) -> bool {
        self.0 & Self::MX != 0
    }

    pub const fn row_column_exchanged(self) -> bool {
        self.0 & Self::MV != 0
    }

    pub const fn bgr(self) -> bool {
        self.0 & Self::BGR != 0
    }

    /// Map the controller's current column/page address to physical GRAM.
    /// Out-of-range addresses return `None` instead of relying on silicon's
    /// undocumented wrap behaviour.
    pub fn map(self, column: u16, row: u16, width: u16, height: u16) -> Option<(u16, u16)> {
        if self.row_column_exchanged() {
            if row >= width || column >= height {
                return None;
            }
            let x = if self.row_order_reversed() {
                width - 1 - row
            } else {
                row
            };
            let y = if self.column_order_reversed() {
                height - 1 - column
            } else {
                column
            };
            Some((x, y))
        } else {
            if column >= width || row >= height {
                return None;
            }
            let x = if self.column_order_reversed() {
                width - 1 - column
            } else {
                column
            };
            let y = if self.row_order_reversed() {
                height - 1 - row
            } else {
                row
            };
            Some((x, y))
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PixelFormat {
    Bits3,
    Bits12,
    Bits16,
    Bits18,
    Bits24,
}

impl PixelFormat {
    pub const fn dcs_value(self) -> u8 {
        match self {
            Self::Bits3 => 0x01,
            Self::Bits12 => 0x03,
            Self::Bits16 => 0x05,
            Self::Bits18 => 0x06,
            Self::Bits24 => 0x07,
        }
    }

    pub const fn from_dcs(value: u8) -> Option<Self> {
        match value {
            0x01 => Some(Self::Bits3),
            0x03 => Some(Self::Bits12),
            0x05 => Some(Self::Bits16),
            0x06 => Some(Self::Bits18),
            0x07 => Some(Self::Bits24),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Gram {
    width: u16,
    height: u16,
    pixels: Vec<Rgb888>,
    generation: u64,
}

impl Gram {
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            pixels: vec![Rgb888::BLACK; usize::from(width) * usize::from(height)],
            generation: 0,
        }
    }

    pub const fn width(&self) -> u16 {
        self.width
    }
    pub const fn height(&self) -> u16 {
        self.height
    }
    pub const fn generation(&self) -> u64 {
        self.generation
    }
    pub fn pixels(&self) -> &[Rgb888] {
        &self.pixels
    }

    pub fn get(&self, x: u16, y: u16) -> Option<Rgb888> {
        self.index(x, y).map(|index| self.pixels[index])
    }

    pub fn set(&mut self, x: u16, y: u16, pixel: Rgb888) -> bool {
        let Some(index) = self.index(x, y) else {
            return false;
        };
        self.pixels[index] = pixel;
        self.generation = self.generation.wrapping_add(1);
        true
    }

    pub fn clear(&mut self, pixel: Rgb888) {
        self.pixels.fill(pixel);
        self.generation = self.generation.wrapping_add(1);
    }

    fn index(&self, x: u16, y: u16) -> Option<usize> {
        (x < self.width && y < self.height)
            .then_some(usize::from(y) * usize::from(self.width) + usize::from(x))
    }
}

#[derive(Debug, Error, Eq, PartialEq)]
pub enum PixelDecodeError {
    #[error("pixel format value 0x{0:02x} is reserved")]
    ReservedFormat(u8),
}

/// Incremental unpacker. It intentionally retains an incomplete pixel across
/// Data records, matching a bus whose D/C record boundaries carry no timing.
#[derive(Clone, Debug)]
pub struct PixelUnpacker {
    format: PixelFormat,
    pending: VecDeque<u8>,
}

impl PixelUnpacker {
    pub fn new(format: PixelFormat) -> Self {
        Self {
            format,
            pending: VecDeque::new(),
        }
    }

    pub const fn format(&self) -> PixelFormat {
        self.format
    }

    pub fn set_format(&mut self, format: PixelFormat) {
        self.format = format;
        self.pending.clear();
    }

    pub fn reset_alignment(&mut self) {
        self.pending.clear();
    }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<Rgb888> {
        self.pending.extend(bytes.iter().copied());
        let mut pixels = Vec::new();
        match self.format {
            PixelFormat::Bits3 => {
                while let Some(value) = self.pending.pop_front() {
                    pixels.push(Rgb888::new(
                        if value & 0x04 != 0 { 255 } else { 0 },
                        if value & 0x02 != 0 { 255 } else { 0 },
                        if value & 0x01 != 0 { 255 } else { 0 },
                    ));
                }
            }
            PixelFormat::Bits12 => {
                while self.pending.len() >= 3 {
                    let first = self.pending.pop_front().unwrap();
                    let middle = self.pending.pop_front().unwrap();
                    let last = self.pending.pop_front().unwrap();
                    pixels.push(Rgb888::new(
                        expand4(first >> 4),
                        expand4(first),
                        expand4(middle >> 4),
                    ));
                    pixels.push(Rgb888::new(
                        expand4(middle),
                        expand4(last >> 4),
                        expand4(last),
                    ));
                }
            }
            PixelFormat::Bits16 => {
                while self.pending.len() >= 2 {
                    let high = self.pending.pop_front().unwrap();
                    let low = self.pending.pop_front().unwrap();
                    let packed = u16::from_be_bytes([high, low]);
                    pixels.push(Rgb888::new(
                        expand5((packed >> 11) as u8),
                        expand6((packed >> 5) as u8),
                        expand5(packed as u8),
                    ));
                }
            }
            PixelFormat::Bits18 => {
                while self.pending.len() >= 3 {
                    pixels.push(Rgb888::new(
                        expand6(self.pending.pop_front().unwrap() >> 2),
                        expand6(self.pending.pop_front().unwrap() >> 2),
                        expand6(self.pending.pop_front().unwrap() >> 2),
                    ));
                }
            }
            PixelFormat::Bits24 => {
                while self.pending.len() >= 3 {
                    pixels.push(Rgb888::new(
                        self.pending.pop_front().unwrap(),
                        self.pending.pop_front().unwrap(),
                        self.pending.pop_front().unwrap(),
                    ));
                }
            }
        }
        pixels
    }
}

const fn expand4(value: u8) -> u8 {
    (value & 0x0f) * 0x11
}
const fn expand5(value: u8) -> u8 {
    let value = value & 0x1f;
    (value << 3) | (value >> 2)
}
const fn expand6(value: u8) -> u8 {
    let value = value & 0x3f;
    (value << 2) | (value >> 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_all_documented_formats_across_chunks() {
        let mut three = PixelUnpacker::new(PixelFormat::Bits3);
        assert_eq!(
            three.push(&[0x04, 0x03]),
            vec![Rgb888::new(255, 0, 0), Rgb888::new(0, 255, 255)]
        );

        let mut twelve = PixelUnpacker::new(PixelFormat::Bits12);
        assert!(twelve.push(&[0xf1]).is_empty());
        assert_eq!(
            twelve.push(&[0x28, 0x0f]),
            vec![Rgb888::new(255, 17, 34), Rgb888::new(136, 0, 255)]
        );

        let mut sixteen = PixelUnpacker::new(PixelFormat::Bits16);
        assert_eq!(sixteen.push(&[0xf8, 0x00]), vec![Rgb888::new(255, 0, 0)]);
        let mut eighteen = PixelUnpacker::new(PixelFormat::Bits18);
        assert_eq!(
            eighteen.push(&[0xfc, 0x80, 0x00]),
            vec![Rgb888::new(255, 130, 0)]
        );
        let mut twenty_four = PixelUnpacker::new(PixelFormat::Bits24);
        assert_eq!(twenty_four.push(&[1, 2, 3]), vec![Rgb888::new(1, 2, 3)]);
    }

    #[test]
    fn frame_snapshot_reuses_rgb_output_buffer() {
        let frame = FrameSnapshot {
            width: 2,
            height: 1,
            pixels: vec![Rgb888::new(1, 2, 3), Rgb888::new(4, 5, 6)],
            generation: 0,
            refresh_rate_millihz: 60_000,
        };
        let mut bytes = Vec::with_capacity(32);
        frame.write_rgb_bytes(&mut bytes);

        assert_eq!(bytes, [1, 2, 3, 4, 5, 6]);
        assert!(bytes.capacity() >= 32);
    }

    #[test]
    fn madctl_maps_and_rejects_out_of_range() {
        assert_eq!(
            Madctl(Madctl::MX | Madctl::MY).map(2, 3, 10, 20),
            Some((7, 16))
        );
        assert_eq!(Madctl(Madctl::MV).map(3, 2, 10, 20), Some((2, 3)));
        assert_eq!(
            Madctl(Madctl::MV | Madctl::MX | Madctl::MY).map(3, 2, 10, 20),
            Some((7, 16))
        );
        assert_eq!(Madctl(Madctl::MV).map(3, 10, 10, 20), None);
    }
}
