//! Layout regions with PP-DocLayout_plus-L (RT-DETR).

use std::path::Path;

use anyhow::{Result, anyhow};
use image::RgbImage;
use image::imageops::FilterType;
use ort::session::Session;
use ort::value::Tensor;
use pdftomd_core::analysis::{Region, RegionKind};
use pdftomd_core::geometry::Rect;

use crate::device::{Acceleration, Device};
use crate::session::{load_on, to_chw};

const SIZE: usize = 800;
const SCORE_THRESHOLD: f32 = 0.5;

pub struct LayoutDetector {
    session: Session,
    labels: Vec<String>,
    pub device: Device,
}

impl LayoutDetector {
    pub fn load(model: &Path, config: &serde_yaml::Value, acceleration: Acceleration) -> Result<Self> {
        let labels = config
            .get("label_list")
            .and_then(|l| l.as_sequence())
            .ok_or_else(|| anyhow!("label_list missing from the layout model config"))?
            .iter()
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .collect();
        let (session, device) = load_on(model, acceleration)?;
        Ok(Self { session, labels, device })
    }

    pub fn detect(&mut self, image: &RgbImage) -> Result<Vec<Region>> {
        let (w, h) = (image.width() as f32, image.height() as f32);
        let resized = image::imageops::resize(image, SIZE as u32, SIZE as u32, FilterType::CatmullRom);
        let input = to_chw(&resized, SIZE, SIZE, [0.0; 3], [1.0; 3], false, 0.0);
        let image_t = Tensor::from_array(([1usize, 3, SIZE, SIZE], input)).map_err(|e| anyhow!("{e}"))?;
        let shape_t = Tensor::from_array(([1usize, 2], vec![SIZE as f32, SIZE as f32])).map_err(|e| anyhow!("{e}"))?;
        let scale_t =
            Tensor::from_array(([1usize, 2], vec![SIZE as f32 / h, SIZE as f32 / w])).map_err(|e| anyhow!("{e}"))?;
        let outputs = self
            .session
            .run(ort::inputs!["im_shape" => shape_t, "image" => image_t, "scale_factor" => scale_t])
            .map_err(|e| anyhow!("{e}"))?;
        let (_, raw) = outputs[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;

        let mut found: Vec<(usize, Region)> = raw
            .as_chunks::<6>()
            .0
            .iter()
            .filter(|r| r[1] >= SCORE_THRESHOLD)
            .filter_map(|r| {
                let class = r[0] as usize;
                let label = self.labels.get(class)?;
                let bbox = Rect::new(r[2].clamp(0.0, w), r[3].clamp(0.0, h), r[4].clamp(0.0, w), r[5].clamp(0.0, h));
                (bbox.area() > 1.0).then(|| (class, Region { kind: region_kind(label), bbox, score: r[1] }))
            })
            .collect();
        found.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
        Ok(suppress(found))
    }
}

/// Maps PP-DocLayout labels onto the kinds the pipeline uses.
pub fn region_kind(label: &str) -> RegionKind {
    match label {
        "doc_title" => RegionKind::DocTitle,
        "paragraph_title" => RegionKind::Title,
        "text" | "abstract" | "content" | "reference" | "reference_content" => RegionKind::Text,
        "table" => RegionKind::Table,
        "formula" => RegionKind::Formula,
        "image" | "chart" | "seal" => RegionKind::Figure,
        "figure_title" => RegionKind::Caption,
        "header" => RegionKind::Header,
        "footer" => RegionKind::Footer,
        "number" => RegionKind::PageNumber,
        "footnote" => RegionKind::Footnote,
        _ => RegionKind::Other,
    }
}

fn iou(a: &Rect, b: &Rect) -> f32 {
    let w = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0);
    let h = (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0);
    let inter = w * h;
    let union = a.area() + b.area() - inter;
    if union <= 0.0 { 0.0 } else { inter / union }
}

/// Non-maximum suppression: drops a box overlapping a better one of the same
/// class (IoU > 0.6) or of any class (IoU > 0.98). Input is sorted by score.
pub fn suppress(sorted: Vec<(usize, Region)>) -> Vec<Region> {
    let mut kept: Vec<(usize, Region)> = Vec::new();
    for (class, region) in sorted {
        let clash = kept.iter().any(|(c, k)| {
            let o = iou(&k.bbox, &region.bbox);
            (*c == class && o > 0.6) || o > 0.98
        });
        if !clash {
            kept.push((class, region));
        }
    }
    kept.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(x0: f32, score: f32) -> Region {
        Region { kind: RegionKind::Text, bbox: Rect::new(x0, 0.0, x0 + 100.0, 50.0), score }
    }

    #[test]
    fn overlapping_boxes_of_one_class_are_merged() {
        let kept = suppress(vec![(2, region(0.0, 0.9)), (2, region(5.0, 0.8)), (2, region(300.0, 0.7))]);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].score, 0.9);
    }

    #[test]
    fn different_classes_may_overlap() {
        let kept = suppress(vec![(2, region(0.0, 0.9)), (8, region(5.0, 0.8))]);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn labels_map_to_kinds() {
        assert_eq!(region_kind("table"), RegionKind::Table);
        assert_eq!(region_kind("chart"), RegionKind::Figure);
        assert_eq!(region_kind("formula_number"), RegionKind::Other);
    }
}
