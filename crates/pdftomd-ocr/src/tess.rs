//! Line recognition with Tesseract models (`tessdata_best`), through the
//! pure-Rust `tesseroxide` port. Used for scripts PaddleOCR has no model for.
//! Lines come from PaddleOCR's text detector, so layout stays the same.

use std::path::Path;

use anyhow::{Result, anyhow};
use image::{Rgb, RgbImage};
use tesseroxide::{Engine, Options, Pix};

/// White space added around a line crop: Tesseract reads tight crops poorly.
const PAD: u32 = 10;

pub struct TessReader {
    engine: Engine,
}

impl TessReader {
    pub fn load(path: &Path) -> Result<Self> {
        let path = path.to_str().ok_or_else(|| anyhow!("model path is not UTF-8: {}", path.display()))?;
        let engine = Engine::load(path).map_err(|e| anyhow!("loading {path}: {e}"))?;
        Ok(Self { engine })
    }

    /// Reads each line crop; confidence is the mean word confidence, 0–1.
    pub fn recognize(&self, crops: &[RgbImage]) -> Result<Vec<(String, f32)>> {
        let mut session = self.engine.session();
        let options = Options::default();
        let mut out = Vec::with_capacity(crops.len());
        for crop in crops {
            let padded = pad(crop);
            let (w, h) = padded.dimensions();
            let pix = Pix::from_rgb(w as usize, h as usize, padded.into_raw()).map_err(|e| anyhow!("{e}"))?;
            // Tiny or odd crops are skipped, as Tesseract itself does.
            let Ok(line) = session.recognize_line(&pix, &options) else {
                out.push((String::new(), 0.0));
                continue;
            };
            let confidence = if line.words.is_empty() {
                0.0
            } else {
                line.words.iter().map(|w| w.confidence()).sum::<f32>() / line.words.len() as f32 / 100.0
            };
            out.push((line.text.trim().to_string(), confidence.clamp(0.0, 1.0)));
        }
        Ok(out)
    }
}

fn pad(crop: &RgbImage) -> RgbImage {
    let mut out = RgbImage::from_pixel(crop.width() + 2 * PAD, crop.height() + 2 * PAD, Rgb([255, 255, 255]));
    image::imageops::replace(&mut out, crop, PAD as i64, PAD as i64);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_get_a_white_border() {
        let crop = RgbImage::from_pixel(4, 2, Rgb([0, 0, 0]));
        let out = pad(&crop);
        assert_eq!(out.dimensions(), (4 + 2 * PAD, 2 + 2 * PAD));
        assert_eq!(out.get_pixel(0, 0), &Rgb([255, 255, 255]));
        assert_eq!(out.get_pixel(PAD, PAD), &Rgb([0, 0, 0]));
    }
}
