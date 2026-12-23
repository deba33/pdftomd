//! Table structure with SLANet_plus: HTML structure tokens and a box per cell.

use std::path::Path;

use anyhow::{Result, anyhow, bail};
use image::RgbImage;
use image::imageops::FilterType;
use ort::session::Session;
use ort::value::Tensor;
use pdftomd_core::analysis::{TableCell, TableStructure};
use pdftomd_core::geometry::Rect;

use crate::device::{Acceleration, Device};
use crate::session::{load_on, to_chw};

const SIZE: usize = 488;
const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const STD: [f32; 3] = [0.229, 0.224, 0.225];

pub struct TableRecognizer {
    session: Session,
    tokens: Vec<String>,
    pub device: Device,
}

/// The token list PaddleOCR's `TableLabelDecode` builds from the dictionary
/// (with `merge_no_span_structure`): `<td>` becomes `<td></td>`, and `sos` /
/// `eos` surround the list.
pub fn token_list(dict: Vec<String>) -> Vec<String> {
    let mut dict = dict;
    if !dict.iter().any(|t| t == "<td></td>") {
        dict.push("<td></td>".into());
    }
    dict.retain(|t| t != "<td>");
    let mut tokens = vec!["sos".to_string()];
    tokens.extend(dict);
    tokens.push("eos".into());
    tokens
}

impl TableRecognizer {
    pub fn load(model: &Path, dict: Vec<String>, acceleration: Acceleration) -> Result<Self> {
        let (session, device) = load_on(model, acceleration)?;
        Ok(Self { session, tokens: token_list(dict), device })
    }

    pub fn recognize(&mut self, image: &RgbImage) -> Result<Option<TableStructure>> {
        let (w, h) = (image.width() as f32, image.height() as f32);
        let ratio = SIZE as f32 / w.max(h);
        let (rw, rh) = (((w * ratio).round() as u32).max(1), ((h * ratio).round() as u32).max(1));
        let resized = image::imageops::resize(image, rw, rh, FilterType::Triangle);
        let input = to_chw(&resized, SIZE, SIZE, MEAN, STD, true, 0.0);
        let tensor = Tensor::from_array(([1usize, 3, SIZE, SIZE], input)).map_err(|e| anyhow!("{e}"))?;
        let outputs = self.session.run(ort::inputs![tensor]).map_err(|e| anyhow!("{e}"))?;
        let (loc_shape, loc) = outputs[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        let (prob_shape, probs) = outputs[1].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        let steps = prob_shape[1] as usize;
        let vocab = prob_shape[2] as usize;
        if vocab != self.tokens.len() || loc_shape[2] != 8 {
            bail!("unexpected table model outputs ({vocab} tokens, dictionary has {})", self.tokens.len());
        }

        let mut structure = Vec::new();
        let mut boxes = Vec::new();
        for t in 0..steps {
            let row = &probs[t * vocab..(t + 1) * vocab];
            let best = row.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).unwrap_or(0);
            let token = self.tokens[best].as_str();
            if t > 0 && token == "eos" {
                break;
            }
            if token == "sos" || token == "eos" {
                continue;
            }
            if matches!(token, "<td>" | "<td" | "<td></td>") {
                let b = &loc[t * 8..t * 8 + 8];
                // Normalised to the padded square; undo the resize ratio.
                let xs = [b[0], b[2], b[4], b[6]].map(|v| v * SIZE as f32 / ratio);
                let ys = [b[1], b[3], b[5], b[7]].map(|v| v * SIZE as f32 / ratio);
                let fold = |v: [f32; 4], f: fn(f32, f32) -> f32, init: f32| v.into_iter().fold(init, f);
                boxes.push(Rect::new(
                    fold(xs, f32::min, f32::MAX).clamp(0.0, w),
                    fold(ys, f32::min, f32::MAX).clamp(0.0, h),
                    fold(xs, f32::max, f32::MIN).clamp(0.0, w),
                    fold(ys, f32::max, f32::MIN).clamp(0.0, h),
                ));
            }
            structure.push(token.to_string());
        }
        Ok(build_grid(&structure, &boxes))
    }
}

/// Places cells described by HTML structure tokens on a grid, honouring
/// row and column spans. `boxes` holds one box per cell, in token order.
pub fn build_grid(tokens: &[String], boxes: &[Rect]) -> Option<TableStructure> {
    let mut cells = Vec::new();
    let mut occupied: Vec<Vec<bool>> = Vec::new();
    let mut row: Option<usize> = None;
    let mut col = 0usize;
    let mut pending: Option<(usize, usize)> = None; // spans of a `<td ...>` being read
    let mut next_box = 0usize;

    let place =
        |row: usize, col: &mut usize, rs: usize, cs: usize, occupied: &mut Vec<Vec<bool>>, next_box: &mut usize| {
            while occupied.len() < row + rs {
                occupied.push(Vec::new());
            }
            while occupied[row].get(*col).copied().unwrap_or(false) {
                *col += 1;
            }
            for cells in occupied.iter_mut().skip(row).take(rs) {
                if cells.len() < *col + cs {
                    cells.resize(*col + cs, false);
                }
                cells[*col..*col + cs].fill(true);
            }
            let bbox = boxes.get(*next_box).copied().unwrap_or_default();
            *next_box += 1;
            let cell = TableCell { row, col: *col, row_span: rs, col_span: cs, bbox };
            *col += cs;
            cell
        };

    for token in tokens {
        match token.as_str() {
            "<tr>" => {
                row = Some(row.map_or(0, |r| r + 1));
                col = 0;
            }
            "<td></td>" | "<td>" => {
                let r = *row.get_or_insert(0);
                cells.push(place(r, &mut col, 1, 1, &mut occupied, &mut next_box));
            }
            "<td" => pending = Some((1, 1)),
            ">" => {
                if let Some((rs, cs)) = pending.take() {
                    let r = *row.get_or_insert(0);
                    cells.push(place(r, &mut col, rs, cs, &mut occupied, &mut next_box));
                }
            }
            attr if attr.trim_start().starts_with("colspan=") || attr.trim_start().starts_with("rowspan=") => {
                let n: usize = attr.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(1);
                if let Some((rs, cs)) = pending.as_mut() {
                    if attr.contains("colspan") {
                        *cs = n.max(1);
                    } else {
                        *rs = n.max(1);
                    }
                }
            }
            _ => {}
        }
    }
    let rows = occupied.len();
    let cols = occupied.iter().map(Vec::len).max().unwrap_or(0);
    (rows > 0 && cols > 0 && !cells.is_empty()).then_some(TableStructure { rows, cols, cells })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<String> {
        s.split('|').map(String::from).collect()
    }

    #[test]
    fn token_list_matches_paddle() {
        let t = token_list(toks("<thead>|<tr>|<td>|<td|>|</td>"));
        assert_eq!(t, toks("sos|<thead>|<tr>|<td|>|</td>|<td></td>|eos"));
    }

    #[test]
    fn simple_grid() {
        let tokens = toks("<tbody>|<tr>|<td></td>|<td></td>|</tr>|<tr>|<td></td>|<td></td>|</tr>|</tbody>");
        let boxes: Vec<Rect> = (0..4).map(|i| Rect::new(i as f32, 0.0, i as f32 + 1.0, 1.0)).collect();
        let g = build_grid(&tokens, &boxes).unwrap();
        assert_eq!((g.rows, g.cols, g.cells.len()), (2, 2, 4));
        assert_eq!((g.cells[3].row, g.cells[3].col), (1, 1));
        assert_eq!(g.cells[3].bbox, boxes[3]);
    }

    #[test]
    fn spans_push_later_cells_aside() {
        // Row 0: a cell spanning two rows, then a cell; row 1: one cell, placed in column 1.
        let tokens = toks("<tr>|<td| rowspan=\"2\"|>|</td>|<td></td>|</tr>|<tr>|<td></td>|</tr>");
        let g = build_grid(&tokens, &[]).unwrap();
        assert_eq!((g.rows, g.cols), (2, 2));
        assert_eq!((g.cells[0].row_span, g.cells[0].col), (2, 0));
        assert_eq!((g.cells[2].row, g.cells[2].col), (1, 1));

        let tokens = toks("<tr>|<td| colspan=\"3\"|>|</td>|</tr>|<tr>|<td></td>|<td></td>|<td></td>|</tr>");
        let g = build_grid(&tokens, &[]).unwrap();
        assert_eq!((g.rows, g.cols, g.cells[0].col_span), (2, 3, 3));
    }
}
