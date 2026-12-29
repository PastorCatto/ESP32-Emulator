//! The SoC's virtual RGB screen (QEMU's `display.esp.rgb`), shown in the window.
//!
//! Unlike a panel on a SPI bus there is no command stream to decode: the
//! emulator sends whole frames, already composed, and this keeps the latest one
//! where the UI looks for pixels.

use vpb::{Claim, EventSink, Peripheral, Response, Transaction};

use crate::st7789::ScreenHandle;

#[derive(Debug)]
pub struct RgbPanel {
    screen: ScreenHandle,
}

impl RgbPanel {
    pub fn new(screen: ScreenHandle) -> Self {
        RgbPanel { screen }
    }
}

/// A frame as RGB565, or `None` if the sizes do not add up.
fn to_rgb565(width: u16, height: u16, stride: u32, bpp: u8, data: &[u8]) -> Option<Vec<u16>> {
    let bytes_per_pixel = match bpp {
        16 => 2,
        32 => 4,
        _ => return None,
    };
    let (width, height, stride) = (usize::from(width), usize::from(height), stride as usize);
    let row = width * bytes_per_pixel;
    if row == 0 || stride < row || data.len() < stride.checked_mul(height)? {
        return None;
    }

    let mut out = Vec::with_capacity(width * height);
    for line in data.chunks_exact(stride).take(height) {
        match bytes_per_pixel {
            2 => out.extend(
                line[..row].chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])),
            ),
            // XRGB8888, stored blue first.
            _ => out.extend(line[..row].chunks_exact(4).map(|p| {
                (u16::from(p[2] >> 3) << 11) | (u16::from(p[1] >> 2) << 5) | u16::from(p[0] >> 3)
            })),
        }
    }
    Some(out)
}

impl Peripheral for RgbPanel {
    fn kind(&self) -> &str {
        "esp-rgb"
    }

    fn claims(&self) -> Vec<Claim> {
        vec![Claim::Display]
    }

    fn transact(&mut self, tx: &Transaction, _events: &mut dyn EventSink) -> Response {
        let Transaction::DisplayFrame { width, height, stride, bpp, data } = tx else {
            return Response::None;
        };
        // Converted before taking the lock: the UI waits on it to draw.
        let Some(pixels) = to_rgb565(*width, *height, *stride, *bpp, data) else {
            return Response::None;
        };
        let mut screen = match self.screen.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        screen.width = *width;
        screen.height = *height;
        screen.pixels = pixels;
        screen.on = true;
        screen.generation += 1;
        Response::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::st7789::Screen;

    fn send(panel: &mut RgbPanel, width: u16, height: u16, stride: u32, bpp: u8, data: Vec<u8>) {
        let tx = Transaction::DisplayFrame { width, height, stride, bpp, data };
        panel.transact(&tx, &mut Vec::new());
    }

    #[test]
    fn a_frame_takes_the_size_the_guest_chose() {
        let screen = Screen::handle(8, 6, false);
        let mut panel = RgbPanel::new(screen.clone());
        send(&mut panel, 2, 3, 4, 16, [0x00, 0xf8, 0xe0, 0x07].repeat(3));

        let s = screen.lock().unwrap();
        assert_eq!((s.width, s.height), (2, 3));
        assert_eq!(s.pixels, [0xf800, 0x07e0].repeat(3));
        assert!(s.on);
        assert_eq!(s.generation, 1);
    }

    #[test]
    fn thirty_two_bit_frames_are_narrowed_and_row_padding_skipped() {
        let screen = Screen::handle(1, 1, false);
        let mut panel = RgbPanel::new(screen.clone());
        // One red pixel then one blue, each row followed by four spare bytes.
        send(&mut panel, 1, 2, 8, 32, vec![0, 0, 255, 0, 9, 9, 9, 9, 255, 0, 0, 0, 9, 9, 9, 9]);
        assert_eq!(screen.lock().unwrap().pixels, [0xf800, 0x001f]);
    }

    #[test]
    fn a_short_frame_is_ignored() {
        let screen = Screen::handle(2, 2, false);
        let mut panel = RgbPanel::new(screen.clone());
        send(&mut panel, 2, 2, 4, 16, vec![0xff; 7]);
        assert_eq!(screen.lock().unwrap().generation, 0);
    }
}
