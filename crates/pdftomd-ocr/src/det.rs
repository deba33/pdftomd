//! Text detection with a DB (differentiable binarisation) model.

use std::path::Path;

use anyhow::{Result, anyhow};
use image::RgbImage;
use image::imageops::FilterType;
use ort::session::Session;
use ort::value::Tensor;
use pdftomd_core::geometry::Rect;

use crate::device::{Acceleration, Device};
use crate::session::{load_on, to_chw};

const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];
/// Shortest side the image is scaled up to (PaddleOCR's default).
const MIN_SIDE: f32 = 736.0;
/// Longest side the model accepts.
const MAX_SIDE: f32 = 4000.0;

#[derive(Debug, Clone, Copy)]
pub struct DbParams {
    pub thresh: f32,
    pub box_thresh: f32,
    pub unclip_ratio: f32,
    pub max_candidates: usize,
}

impl Default for DbParams {
    fn default() -> Self {
        // PP-OCRv6 det inference.yml
        Self { thresh: 0.2, box_thresh: 0.45, unclip_ratio: 1.4, max_candidates: 3000 }
    }
}

pub struct TextDetector {
    session: Session,
    params: DbParams,
    pub device: Device,
}

impl TextDetector {
    pub fn load(model: &Path, config: Option<&serde_yaml::Value>, acceleration: Acceleration) -> Result<Self> {
        let mut params = DbParams::default();
        if let Some(post) = config.and_then(|c| c.get("PostProcess")) {
            let f = |k: &str| post.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
            params.thresh = f("thresh").unwrap_or(params.thresh);
            params.box_thresh = f("box_thresh").unwrap_or(params.box_thresh);
            params.unclip_ratio = f("unclip_ratio").unwrap_or(params.unclip_ratio);
        }
        let (session, device) = load_on(model, acceleration)?;
        Ok(Self { session, params, device })
    }

    /// Text boxes in the image's pixels.
    pub fn detect(&mut self, image: &RgbImage) -> Result<Vec<Rect>> {
        let (w0, h0) = (image.width() as f32, image.height() as f32);
        let (w, h) = detection_size(w0, h0);
        let resized = image::imageops::resize(image, w as u32, h as u32, FilterType::Triangle);
        let input = to_chw(&resized, w, h, MEAN, STD, true, 0.0);
        let tensor = Tensor::from_array(([1usize, 3, h, w], input)).map_err(|e| anyhow!("{e}"))?;
        let outputs = self.session.run(ort::inputs![tensor]).map_err(|e| anyhow!("{e}"))?;
        let (shape, prob) = outputs[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        let (mh, mw) = (shape[shape.len() - 2] as usize, shape[shape.len() - 1] as usize);
        let boxes = db_postprocess(prob, mw, mh, &self.params);
        let (sx, sy) = (w0 / mw as f32, h0 / mh as f32);
        Ok(boxes
            .into_iter()
            .map(|b| Rect::new((b.x0 * sx).max(0.0), (b.y0 * sy).max(0.0), (b.x1 * sx).min(w0), (b.y1 * sy).min(h0)))
            .collect())
    }
}

/// Model input size: shortest side at least [`MIN_SIDE`], longest at most
/// [`MAX_SIDE`], both multiples of 32.
pub fn detection_size(w: f32, h: f32) -> (usize, usize) {
    let mut scale = 1.0f32;
    if w.min(h) < MIN_SIDE {
        scale = MIN_SIDE / w.min(h);
    }
    if w.max(h) * scale > MAX_SIDE {
        scale = MAX_SIDE / w.max(h);
    }
    let round32 = |v: f32| (((v * scale) / 32.0).round() as usize * 32).max(32);
    (round32(w), round32(h))
}

/// Turns a probability map into axis-aligned text boxes (map pixels).
pub fn db_postprocess(prob: &[f32], width: usize, height: usize, p: &DbParams) -> Vec<Rect> {
    let mut visited = vec![false; width * height];
    let mut boxes = Vec::new();
    let mut stack = Vec::new();
    for start in 0..width * height {
        if visited[start] || prob[start] <= p.thresh {
            continue;
        }
        // Flood fill one component.
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        visited[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % width, i / width);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            let mut visit = |j: usize| {
                if !visited[j] && prob[j] > p.thresh {
                    visited[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < width {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - width);
            }
            if y + 1 < height {
                visit(i + width);
            }
        }

        let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        if bw.min(bh) < 3.0 {
            continue;
        }
        // Box score: mean probability inside the box (PaddleOCR's "fast" score).
        let mut sum = 0.0f32;
        for y in y0..=y1 {
            sum += prob[y * width + x0..=y * width + x1].iter().sum::<f32>();
        }
        let score = sum / (bw * bh);
        if score < p.box_thresh {
            continue;
        }
        // Unclip: grow the shrunk text kernel back to the full text box.
        let d = bw * bh * p.unclip_ratio / (2.0 * (bw + bh));
        let b = Rect::new(x0 as f32 - d, y0 as f32 - d, x1 as f32 + 1.0 + d, y1 as f32 + 1.0 + d);
        if b.width().min(b.height()) < 5.0 {
            continue;
        }
        boxes.push(b);
        if boxes.len() >= p.max_candidates {
            break;
        }
    }
    boxes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_multiples_of_32() {
        assert_eq!(detection_size(1654.0, 2339.0), (1664, 2336));
        let (w, h) = detection_size(300.0, 100.0);
        assert_eq!(h, 736);
        assert_eq!(w % 32, 0);
        let (w, h) = detection_size(8000.0, 1000.0);
        assert!(w <= 4000 && h % 32 == 0);
    }

    #[test]
    fn finds_and_unclips_two_text_kernels() {
        let (w, h) = (60usize, 30usize);
        let mut prob = vec![0.0f32; w * h];
        for y in 5..10 {
            for x in 5..25 {
                prob[y * w + x] = 0.9;
            }
        }
        for y in 18..24 {
            for x in 30..55 {
                prob[y * w + x] = 0.8;
            }
        }
        prob[2 * w + 50] = 0.95; // a lone pixel is ignored
        let boxes = db_postprocess(&prob, w, h, &DbParams::default());
        assert_eq!(boxes.len(), 2);
        let first = boxes[0];
        assert!(first.x0 < 5.0 && first.x1 > 25.0 && first.y0 < 5.0 && first.y1 > 10.0);
    }

    #[test]
    fn faint_regions_are_dropped() {
        let (w, h) = (20usize, 20usize);
        let mut prob = vec![0.0f32; w * h];
        for y in 5..15 {
            for x in 5..15 {
                prob[y * w + x] = 0.3; // above thresh, below box_thresh
            }
        }
        assert!(db_postprocess(&prob, w, h, &DbParams::default()).is_empty());
    }
}
