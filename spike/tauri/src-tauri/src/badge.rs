//! Draws the tray icon in code: a ring with a dot, plus an optional red count badge.
//! Windows has no text next to a tray icon, so a count has to live inside the 16-32px image.
use tauri::image::Image;

const SIZE: u32 = 32;

const DIGITS: [[u8; 5]; 11] = [
    [0b111, 0b101, 0b101, 0b101, 0b111], // 0
    [0b010, 0b110, 0b010, 0b010, 0b111], // 1
    [0b111, 0b001, 0b111, 0b100, 0b111], // 2
    [0b111, 0b001, 0b111, 0b001, 0b111], // 3
    [0b101, 0b101, 0b111, 0b001, 0b001], // 4
    [0b111, 0b100, 0b111, 0b001, 0b111], // 5
    [0b111, 0b100, 0b111, 0b101, 0b111], // 6
    [0b111, 0b001, 0b001, 0b001, 0b001], // 7
    [0b111, 0b101, 0b111, 0b101, 0b111], // 8
    [0b111, 0b101, 0b111, 0b001, 0b111], // 9
    [0b000, 0b010, 0b111, 0b010, 0b000], // +
];

struct Canvas(Vec<u8>);

impl Canvas {
    fn blend(&mut self, x: u32, y: u32, rgb: [u8; 3], alpha: f32) {
        if x >= SIZE || y >= SIZE || alpha <= 0.0 {
            return;
        }
        let a = alpha.min(1.0);
        let i = ((y * SIZE + x) * 4) as usize;
        let dst_a = self.0[i + 3] as f32 / 255.0;
        let out_a = a + dst_a * (1.0 - a);
        for c in 0..3 {
            let src = rgb[c] as f32;
            let dst = self.0[i + c] as f32;
            self.0[i + c] = ((src * a + dst * dst_a * (1.0 - a)) / out_a.max(1e-6)) as u8;
        }
        self.0[i + 3] = (out_a * 255.0) as u8;
    }

    fn shape(&mut self, rgb: [u8; 3], coverage: impl Fn(f32, f32) -> f32) {
        for y in 0..SIZE {
            for x in 0..SIZE {
                self.blend(x, y, rgb, coverage(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }
}

pub fn tray_icon(badge: Option<u32>) -> Image<'static> {
    let mut canvas = Canvas(vec![0; (SIZE * SIZE * 4) as usize]);
    let template = cfg!(target_os = "macos") && badge.is_none();
    let ink = if template { [0, 0, 0] } else { [0x3b, 0x82, 0xf6] };
    let (cx, cy) = (16.0, 16.0);
    canvas.shape(ink, |x, y| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        let ring = 0.5 + 1.75 - (d - 11.5).abs();
        let dot = 0.5 + 4.0 - d;
        ring.max(dot).clamp(0.0, 1.0)
    });

    if let Some(n) = badge.filter(|n| *n > 0) {
        let glyphs: Vec<usize> = if n > 9 { vec![9, 10] } else { vec![n as usize] };
        let scale = 2u32;
        let text_w = glyphs.len() as u32 * 3 * scale + (glyphs.len() as u32 - 1) * scale;
        let (right, bottom, h) = (32.0f32, 32.0f32, 17.0f32);
        let w = (text_w as f32 + 7.0).max(h);
        let (left, top, r) = (right - w, bottom - h, h / 2.0);
        canvas.shape([0xe5, 0x48, 0x4d], |x, y| {
            let sx = x.clamp(left + r, right - r);
            let d = ((x - sx).powi(2) + (y - (top + r)).powi(2)).sqrt();
            (0.5 + r - d).clamp(0.0, 1.0)
        });
        let x0 = (left + (w - text_w as f32) / 2.0).round() as u32;
        let y0 = (top + (h - 5.0 * scale as f32) / 2.0).round() as u32;
        for (gi, g) in glyphs.iter().enumerate() {
            let gx = x0 + gi as u32 * 4 * scale;
            for (row, bits) in DIGITS[*g].iter().enumerate() {
                for col in 0..3u32 {
                    if bits & (0b100 >> col) != 0 {
                        for dy in 0..scale {
                            for dx in 0..scale {
                                canvas.blend(gx + col * scale + dx, y0 + row as u32 * scale + dy, [255, 255, 255], 1.0);
                            }
                        }
                    }
                }
            }
        }
    }
    Image::new_owned(canvas.0, SIZE, SIZE)
}

#[cfg(test)]
mod tests {
    /// `BADGE_DUMP=dir cargo test dump -- --ignored` writes the icons as raw RGBA for viewing.
    #[test]
    #[ignore]
    fn dump() {
        let dir = std::env::var("BADGE_DUMP").expect("BADGE_DUMP");
        for (name, badge) in [("plain", None), ("3", Some(3)), ("12", Some(12))] {
            let icon = super::tray_icon(badge);
            std::fs::write(format!("{dir}/badge-{name}.rgba"), icon.rgba()).unwrap();
        }
    }
}
