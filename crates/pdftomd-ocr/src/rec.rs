//! Text line recognition with a CTC model.

use std::path::Path;

use anyhow::{Result, anyhow, bail};
use image::RgbImage;
use image::imageops::FilterType;
use ort::session::Session;
use ort::value::Tensor;

use crate::device::{Acceleration, Device};
use crate::session::{load_on, to_chw};

const HEIGHT: usize = 48;
/// Narrowest batch width (PaddleOCR's 48×320 input).
const MIN_WIDTH: usize = 320;
const MAX_WIDTH: usize = 3200;
const BATCH: usize = 8;

pub struct TextRecognizer {
    session: Session,
    /// Index 0 is the CTC blank.
    labels: Vec<String>,
    pub device: Device,
}

impl TextRecognizer {
    /// `dict` is the model's `character_dict`; the blank and the space are added
    /// as PaddleOCR does.
    pub fn load(model: &Path, dict: Vec<String>, acceleration: Acceleration) -> Result<Self> {
        let mut labels = Vec::with_capacity(dict.len() + 2);
        labels.push(String::new());
        labels.extend(dict);
        labels.push(" ".to_string());
        let (session, device) = load_on(model, acceleration)?;
        Ok(Self { session, labels, device })
    }

    /// Reads each line image; returns `(text, confidence)` in input order.
    pub fn recognize(&mut self, lines: &[RgbImage]) -> Result<Vec<(String, f32)>> {
        let mut order: Vec<usize> = (0..lines.len()).collect();
        order.sort_by(|&a, &b| ratio(&lines[a]).total_cmp(&ratio(&lines[b])));
        let mut results = vec![(String::new(), 0.0f32); lines.len()];

        for chunk in order.chunks(BATCH) {
            let max_ratio = chunk.iter().map(|&i| ratio(&lines[i])).fold(MIN_WIDTH as f32 / HEIGHT as f32, f32::max);
            let width = ((HEIGHT as f32 * max_ratio).ceil() as usize).clamp(MIN_WIDTH, MAX_WIDTH);
            let mut batch = Vec::with_capacity(chunk.len() * 3 * HEIGHT * width);
            for &i in chunk {
                let line = &lines[i];
                let w = ((HEIGHT as f32 * ratio(line)).ceil() as usize).clamp(1, width);
                let resized = image::imageops::resize(line, w as u32, HEIGHT as u32, FilterType::Triangle);
                batch.extend(to_chw(&resized, width, HEIGHT, [0.5; 3], [0.5; 3], true, 0.0));
            }
            let tensor = Tensor::from_array(([chunk.len(), 3, HEIGHT, width], batch)).map_err(|e| anyhow!("{e}"))?;
            let outputs = self.session.run(ort::inputs![tensor]).map_err(|e| anyhow!("{e}"))?;
            let (shape, probs) = outputs[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
            let (steps, classes) = (shape[1] as usize, shape[2] as usize);
            if classes != self.labels.len() {
                bail!("model has {classes} classes but the dictionary has {}", self.labels.len());
            }
            for (k, &i) in chunk.iter().enumerate() {
                let start = k * steps * classes;
                results[i] = ctc_decode(&probs[start..start + steps * classes], steps, classes, &self.labels);
            }
        }
        Ok(results)
    }
}

fn ratio(image: &RgbImage) -> f32 {
    image.width() as f32 / image.height().max(1) as f32
}

/// Greedy CTC decoding: best class per step, collapsing repeats and blanks.
pub fn ctc_decode(probs: &[f32], steps: usize, classes: usize, labels: &[String]) -> (String, f32) {
    let mut text = String::new();
    let mut confidence = 0.0f32;
    let mut kept = 0usize;
    let mut previous = usize::MAX;
    for t in 0..steps {
        let row = &probs[t * classes..(t + 1) * classes];
        let (best, p) = row.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        if best != 0 && best != previous {
            text.push_str(&labels[best]);
            confidence += p;
            kept += 1;
        }
        previous = best;
    }
    (text, if kept > 0 { confidence / kept as f32 } else { 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_repeats_and_blanks() {
        let labels: Vec<String> = ["", "a", "b", " "].iter().map(|s| s.to_string()).collect();
        // steps: a a blank a b space b
        let seq = [1, 1, 0, 1, 2, 3, 2];
        let mut probs = vec![0.0f32; seq.len() * 4];
        for (t, &c) in seq.iter().enumerate() {
            probs[t * 4 + c] = 0.9;
        }
        let (text, conf) = ctc_decode(&probs, seq.len(), 4, &labels);
        assert_eq!(text, "aab b");
        assert!((conf - 0.9).abs() < 1e-6);
    }
}
