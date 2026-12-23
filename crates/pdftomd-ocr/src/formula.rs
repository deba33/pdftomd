//! Formula to LaTeX with pix2text-mfr (a TrOCR-style encoder-decoder).

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use image::RgbImage;
use image::imageops::FilterType;
use ort::session::Session;
use ort::value::Tensor;

use crate::device::{Acceleration, Device};
use crate::session::{load_on, to_chw};

const SIZE: usize = 384;
const BOS: i64 = 1;
const EOS: i64 = 2;
const MAX_TOKENS: usize = 400;

pub struct FormulaRecognizer {
    encoder: Session,
    decoder: Session,
    vocab: Vec<String>,
    pub device: Device,
}

impl FormulaRecognizer {
    pub fn load(encoder: &Path, decoder: &Path, tokenizer: &Path, acceleration: Acceleration) -> Result<Self> {
        let json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tokenizer).with_context(|| format!("reading {}", tokenizer.display()))?,
        )?;
        let map = json["model"]["vocab"].as_object().ok_or_else(|| anyhow!("tokenizer has no vocabulary"))?;
        let mut vocab = vec![String::new(); map.len()];
        for (token, id) in map {
            if let Some(slot) = id.as_u64().and_then(|i| vocab.get_mut(i as usize)) {
                *slot = token.clone();
            }
        }
        let (encoder, enc_device) = load_on(encoder, acceleration)?;
        let (decoder, dec_device) = load_on(decoder, acceleration)?;
        let device = if enc_device == Device::Gpu && dec_device == Device::Gpu { Device::Gpu } else { Device::Cpu };
        Ok(Self { encoder, decoder, vocab, device })
    }

    pub fn recognize(&mut self, image: &RgbImage) -> Result<String> {
        let resized = image::imageops::resize(image, SIZE as u32, SIZE as u32, FilterType::CatmullRom);
        let input = to_chw(&resized, SIZE, SIZE, [0.5; 3], [0.5; 3], false, 0.0);
        let pixels = Tensor::from_array(([1usize, 3, SIZE, SIZE], input)).map_err(|e| anyhow!("{e}"))?;
        let encoded = self.encoder.run(ort::inputs!["pixel_values" => pixels]).map_err(|e| anyhow!("{e}"))?;
        let (enc_shape, enc) = encoded[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        let enc_shape: Vec<usize> = enc_shape.iter().map(|&d| d as usize).collect();
        let enc = enc.to_vec();

        let mut ids = vec![BOS];
        for _ in 0..MAX_TOKENS {
            let input_ids = Tensor::from_array(([1usize, ids.len()], ids.clone())).map_err(|e| anyhow!("{e}"))?;
            let hidden = Tensor::from_array((enc_shape.clone(), enc.clone())).map_err(|e| anyhow!("{e}"))?;
            let out = self
                .decoder
                .run(ort::inputs!["input_ids" => input_ids, "encoder_hidden_states" => hidden])
                .map_err(|e| anyhow!("{e}"))?;
            let (shape, logits) = out[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
            let vocab = shape[2] as usize;
            let last = &logits[(ids.len() - 1) * vocab..ids.len() * vocab];
            let next = last.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i as i64).unwrap_or(EOS);
            if next == EOS {
                break;
            }
            ids.push(next);
        }
        Ok(clean_latex(&decode_byte_level(&ids[1..], &self.vocab)))
    }
}

/// GPT-2's mapping between bytes and the printable characters byte-level BPE uses.
fn byte_decoder() -> HashMap<char, u8> {
    let mut bytes: Vec<u32> = (u32::from(b'!')..=u32::from(b'~')).collect();
    bytes.extend(0xA1..=0xAC);
    bytes.extend(0xAE..=0xFF);
    let mut chars = bytes.clone();
    let mut extra = 0;
    for b in 0..256u32 {
        if !bytes.contains(&b) {
            bytes.push(b);
            chars.push(256 + extra);
            extra += 1;
        }
    }
    bytes.into_iter().zip(chars).map(|(b, c)| (char::from_u32(c).unwrap(), b as u8)).collect()
}

/// Joins token strings and maps them back to UTF-8, skipping special tokens.
pub fn decode_byte_level(ids: &[i64], vocab: &[String]) -> String {
    let decoder = byte_decoder();
    let mut bytes = Vec::new();
    for &id in ids {
        let Some(token) = vocab.get(id as usize) else { continue };
        if token.starts_with('<') && token.ends_with('>') && id < 5 {
            continue; // <pad>, <s>, </s>, <unk>, <mask>
        }
        for ch in token.chars() {
            match decoder.get(&ch) {
                Some(b) => bytes.push(*b),
                None => bytes.extend(ch.to_string().as_bytes()),
            }
        }
    }
    String::from_utf8_lossy(&bytes).trim().to_string()
}

/// Collapses runs of spaces left by tokenisation and drops negative thin
/// spaces (`\!`), which the model adds around operators.
pub fn clean_latex(latex: &str) -> String {
    latex.split_whitespace().filter(|t| *t != "\\!").collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_level_tokens_decode_to_text() {
        let vocab: Vec<String> = ["<pad>", "<s>", "</s>", "<unk>", "<mask>", "\\frac", "{", "a", "}", "Ġ+", "Ġb"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(decode_byte_level(&[1, 5, 6, 7, 8, 9, 10, 2], &vocab), "\\frac{a} + b");
    }

    #[test]
    fn cleanup_drops_negative_spaces() {
        assert_eq!(clean_latex("E  \\! = m c ^ { 2 }"), "E = m c ^ { 2 }");
    }

    #[test]
    fn byte_map_covers_every_byte() {
        let d = byte_decoder();
        assert_eq!(d.len(), 256);
        assert_eq!(d[&'Ġ'], b' ');
        assert_eq!(d[&'a'], b'a');
    }
}
