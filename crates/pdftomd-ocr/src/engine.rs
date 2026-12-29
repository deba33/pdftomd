//! The [`OcrEngine`]: loads installed models on first use and implements the
//! core crate's `PageAnalyzer`. Models run on the GPU through DirectML when
//! one is available (and allowed); a model that fails on the GPU is reloaded
//! on the CPU and the call retried.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use image::RgbImage;
use pdftomd_core::analysis::{PageAnalyzer, Region, TableStructure, TextLine};

use std::collections::HashMap;

use crate::catalog::{Language, LanguageSupport, Pack, is_installed};
use crate::det::TextDetector;
use crate::device::{Acceleration, Device, gpu_name};
use crate::formula::FormulaRecognizer;
use crate::layout::LayoutDetector;
use crate::rec::TextRecognizer;
use crate::session::{read_yaml, yaml_dict};
use crate::table::TableRecognizer;
use crate::tess::TessReader;

/// Lines read with less confidence than this are dropped as noise.
const MIN_CONFIDENCE: f32 = 0.5;
/// A language pack is used when its sample score beats the main model's by
/// this factor.
const PACK_MARGIN: f32 = 1.1;

/// How well a recogniser read a sample: confidence weighted by the number of
/// letters and digits it found. A model that cannot read a script returns
/// near-blank lines, often with high confidence, and so scores close to zero.
/// Lines in the sample used to pick a model for a page.
const SAMPLE_LINES: usize = 6;

/// A loaded language model: a PaddleOCR recogniser or a Tesseract model.
enum LineReader {
    Paddle(TextRecognizer),
    Tesseract(Box<TessReader>),
}

impl LineReader {
    fn recognize(&mut self, crops: &[RgbImage]) -> Result<Vec<(String, f32)>> {
        match self {
            LineReader::Paddle(rec) => rec.recognize(crops),
            LineReader::Tesseract(tess) => tess.recognize(crops),
        }
    }
}

pub fn sample_score(results: &[(String, f32)]) -> f32 {
    results.iter().map(|(text, conf)| conf * text.chars().filter(|c| c.is_alphanumeric()).count() as f32).sum()
}

pub struct OcrEngine {
    dir: PathBuf,
    acceleration: Acceleration,
    text: bool,
    layout: bool,
    math: bool,
    det: Option<TextDetector>,
    rec: Option<TextRecognizer>,
    /// Installed language packs, and their recognisers once loaded.
    language_packs: Vec<Pack>,
    language_rec: HashMap<Pack, LineReader>,
    /// The language model used for the last page read, if any.
    last_pack: Option<Pack>,
    layout_model: Option<LayoutDetector>,
    table: Option<TableRecognizer>,
    formula: Option<FormulaRecognizer>,
}

impl OcrEngine {
    /// An engine for the packs installed in `dir`. Models load on first use.
    pub fn new(dir: &Path) -> Self {
        let mut engine = Self {
            dir: dir.to_path_buf(),
            acceleration: Acceleration::Auto,
            text: false,
            layout: false,
            math: false,
            det: None,
            rec: None,
            language_packs: Vec::new(),
            language_rec: HashMap::new(),
            last_pack: None,
            layout_model: None,
            table: None,
            formula: None,
        };
        engine.refresh();
        engine
    }

    /// Re-checks which packs are installed (after a download). Models already
    /// loaded stay loaded.
    pub fn refresh(&mut self) {
        self.text = is_installed(&self.dir, Pack::Text);
        self.layout = is_installed(&self.dir, Pack::Layout);
        self.math = is_installed(&self.dir, Pack::Math);
        self.language_packs = Pack::ALL.into_iter().filter(|p| !p.is_core() && is_installed(&self.dir, *p)).collect();
    }

    pub fn acceleration(&self) -> Acceleration {
        self.acceleration
    }

    /// Changes where models run; loaded models are reloaded on next use.
    pub fn set_acceleration(&mut self, acceleration: Acceleration) {
        if acceleration != self.acceleration {
            self.acceleration = acceleration;
            self.unload();
        }
    }

    /// Where the loaded models run: `Gpu` when any of them is on the GPU,
    /// `None` before the first model is loaded.
    pub fn device(&self) -> Option<Device> {
        let devices = [
            self.det.as_ref().map(|m| m.device),
            self.rec.as_ref().map(|m| m.device),
            self.layout_model.as_ref().map(|m| m.device),
            self.table.as_ref().map(|m| m.device),
            self.formula.as_ref().map(|m| m.device),
        ];
        let loaded: Vec<Device> = devices.into_iter().flatten().collect();
        if loaded.is_empty() {
            None
        } else if loaded.contains(&Device::Gpu) {
            Some(Device::Gpu)
        } else {
            Some(Device::Cpu)
        }
    }

    /// "GPU (NVIDIA …)" or "CPU", for the log and the status bar.
    pub fn device_label(&self) -> String {
        match (self.device(), gpu_name()) {
            (Some(Device::Gpu), Some(name)) => format!("GPU ({name})"),
            (Some(Device::Gpu), None) => "GPU".into(),
            (Some(Device::Cpu), _) => "CPU".into(),
            (None, Some(name)) if self.acceleration == Acceleration::Auto => format!("GPU ({name})"),
            (None, _) => "CPU".into(),
        }
    }

    fn unload(&mut self) {
        self.det = None;
        self.rec = None;
        self.language_rec.clear();
        self.layout_model = None;
        self.table = None;
        self.formula = None;
    }

    /// Runs `f`; if it fails while models are on the GPU, switches to the CPU
    /// for the rest of the session and tries once more.
    fn with_cpu_fallback<T>(&mut self, f: impl Fn(&mut Self) -> Result<T>) -> Result<T> {
        match f(self) {
            Ok(value) => Ok(value),
            Err(err) if self.device() == Some(Device::Gpu) => {
                eprintln!("GPU inference failed, retrying on the CPU: {err:#}");
                self.acceleration = Acceleration::CpuOnly;
                self.unload();
                f(self)
            }
            Err(err) => Err(err),
        }
    }

    /// The language model used for the last page read, if any (`None`: the
    /// main model). The app uses it to say a page was read by Tesseract.
    pub fn last_pack(&self) -> Option<Pack> {
        self.last_pack
    }

    /// The reader of an installed language pack, loaded on first use.
    fn language_recognizer(&mut self, pack: Pack) -> Result<&mut LineReader> {
        if !self.language_rec.contains_key(&pack) {
            let reader = match pack {
                Pack::Tesseract(model) => LineReader::Tesseract(Box::new(TessReader::load(
                    &self.dir.join("tessdata_best").join(format!("{}.traineddata", model.file())),
                )?)),
                _ => {
                    let dir =
                        self.dir.join(pack.recognizer_dir().ok_or_else(|| anyhow!("{pack:?} is not a language pack"))?);
                    let config = read_yaml(&dir.join("inference.yml"))?;
                    let dict = yaml_dict(&config, "PostProcess")?;
                    LineReader::Paddle(TextRecognizer::load(&dir.join("inference.onnx"), dict, self.acceleration)?)
                }
            };
            self.language_rec.insert(pack, reader);
        }
        Ok(self.language_rec.get_mut(&pack).unwrap())
    }

    /// Which recogniser to use: the pack for `language` when given and
    /// installed; otherwise, with language packs installed, the one that
    /// reads a sample of the lines most confidently (`None` = the main model).
    fn choose_recognizer(&mut self, crops: &[RgbImage], language: Option<&str>) -> Result<Option<Pack>> {
        if let Some(code) = language {
            return Ok(match Language::from_code(code).map(Language::support) {
                Some(LanguageSupport::Pack(pack)) if self.language_packs.contains(&pack) => Some(pack),
                _ => None,
            });
        }
        if self.language_packs.is_empty() || crops.is_empty() {
            return Ok(None);
        }
        // The widest lines carry the most text.
        let mut order: Vec<usize> = (0..crops.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(crops[i].width()));
        let sample: Vec<RgbImage> = order.into_iter().take(SAMPLE_LINES).map(|i| crops[i].clone()).collect();
        let main = sample_score(&self.rec.as_mut().expect("text models loaded").recognize(&sample)?);
        let mut best = (None, main * PACK_MARGIN);
        for pack in self.language_packs.clone() {
            let score = sample_score(&self.language_recognizer(pack)?.recognize(&sample)?);
            if score > best.1 {
                best = (Some(pack), score);
            }
        }
        Ok(best.0)
    }

    fn text_models(&mut self) -> Result<(&mut TextDetector, &mut TextRecognizer)> {
        if !self.text {
            return Err(anyhow!("the text recognition models are not installed"));
        }
        if self.det.is_none() {
            let config = read_yaml(&self.dir.join("PP-OCRv6_small_det/inference.yml")).ok();
            self.det = Some(TextDetector::load(
                &self.dir.join("PP-OCRv6_small_det/inference.onnx"),
                config.as_ref(),
                self.acceleration,
            )?);
        }
        if self.rec.is_none() {
            let config = read_yaml(&self.dir.join("PP-OCRv6_small_rec/inference.yml"))?;
            let dict = yaml_dict(&config, "PostProcess")?;
            self.rec = Some(TextRecognizer::load(
                &self.dir.join("PP-OCRv6_small_rec/inference.onnx"),
                dict,
                self.acceleration,
            )?);
        }
        Ok((self.det.as_mut().unwrap(), self.rec.as_mut().unwrap()))
    }

    fn read_text_once(&mut self, image: &RgbImage, language: Option<&str>) -> Result<Vec<TextLine>> {
        let (det, _) = self.text_models()?;
        let boxes = det.detect(image)?;
        let crops: Vec<RgbImage> = boxes
            .iter()
            .map(|b| {
                let (x, y) = (b.x0.max(0.0) as u32, b.y0.max(0.0) as u32);
                let w = (b.width().ceil() as u32).clamp(1, image.width() - x.min(image.width() - 1));
                let h = (b.height().ceil() as u32).clamp(1, image.height() - y.min(image.height() - 1));
                let crop = image::imageops::crop_imm(image, x, y, w, h).to_image();
                // Vertical boxes are read rotated, as PaddleOCR does.
                if h as f32 >= 1.5 * w as f32 { image::imageops::rotate270(&crop) } else { crop }
            })
            .collect();
        let choice = self.choose_recognizer(&crops, language)?;
        self.last_pack = choice;
        let texts = match choice {
            Some(pack) => self.language_recognizer(pack)?.recognize(&crops)?,
            None => self.rec.as_mut().expect("text models loaded").recognize(&crops)?,
        };
        Ok(boxes
            .into_iter()
            .zip(texts)
            .filter(|(_, (text, conf))| *conf >= MIN_CONFIDENCE && text.chars().any(char::is_alphanumeric))
            .map(|(bbox, (text, confidence))| TextLine { bbox, text, confidence })
            .collect())
    }

    fn detect_layout_once(&mut self, image: &RgbImage) -> Result<Vec<Region>> {
        if self.layout_model.is_none() {
            let config = read_yaml(&self.dir.join("PP-DocLayout_plus-L/inference.yml"))?;
            self.layout_model = Some(LayoutDetector::load(
                &self.dir.join("PP-DocLayout_plus-L/inference.onnx"),
                &config,
                self.acceleration,
            )?);
        }
        self.layout_model.as_mut().unwrap().detect(image)
    }

    fn read_table_once(&mut self, image: &RgbImage) -> Result<Option<TableStructure>> {
        if self.table.is_none() {
            let config = read_yaml(&self.dir.join("SLANet_plus/inference.yml"))?;
            let dict = yaml_dict(&config, "PostProcess")?;
            self.table =
                Some(TableRecognizer::load(&self.dir.join("SLANet_plus/inference.onnx"), dict, self.acceleration)?);
        }
        self.table.as_mut().unwrap().recognize(image)
    }

    fn read_formula_once(&mut self, image: &RgbImage) -> Result<Option<String>> {
        if self.formula.is_none() {
            let d = self.dir.join("pix2text-mfr-1.5");
            self.formula = Some(FormulaRecognizer::load(
                &d.join("encoder_model.onnx"),
                &d.join("decoder_model.onnx"),
                &d.join("tokenizer.json"),
                self.acceleration,
            )?);
        }
        let latex = self.formula.as_mut().unwrap().recognize(image)?;
        Ok((!latex.is_empty()).then_some(latex))
    }
}

impl PageAnalyzer for OcrEngine {
    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.text {
            parts.push("PP-OCRv6 small");
        }
        if self.layout {
            parts.push("PP-DocLayout+ and SLANet+");
        }
        if self.math {
            parts.push("pix2text-mfr");
        }
        if parts.is_empty() {
            "no OCR models".into()
        } else {
            format!("{} on {}", parts.join(", "), self.device_label())
        }
    }

    fn can_read_text(&self) -> bool {
        self.text
    }

    fn can_detect_layout(&self) -> bool {
        self.layout
    }

    fn can_read_tables(&self) -> bool {
        self.layout
    }

    fn can_read_formulas(&self) -> bool {
        self.math
    }

    fn read_text(&mut self, image: &RgbImage, language: Option<&str>) -> Result<Vec<TextLine>> {
        self.with_cpu_fallback(|e| e.read_text_once(image, language))
    }

    fn detect_layout(&mut self, image: &RgbImage) -> Result<Vec<Region>> {
        if !self.layout {
            return Ok(Vec::new());
        }
        self.with_cpu_fallback(|e| e.detect_layout_once(image))
    }

    fn read_table(&mut self, image: &RgbImage) -> Result<Option<TableStructure>> {
        if !self.layout {
            return Ok(None);
        }
        self.with_cpu_fallback(|e| e.read_table_once(image))
    }

    fn read_formula(&mut self, image: &RgbImage) -> Result<Option<String>> {
        if !self.math {
            return Ok(None);
        }
        self.with_cpu_fallback(|e| e.read_formula_once(image))
    }
}

#[cfg(test)]
mod tests {
    use super::sample_score;

    #[test]
    fn blank_but_confident_reads_score_low() {
        let main = vec![("   .".to_string(), 0.99), ("    .".to_string(), 0.90)];
        let eslav = vec![("Москва является".to_string(), 0.97), ("столицей".to_string(), 0.98)];
        assert!(sample_score(&eslav) > 10.0 * sample_score(&main).max(0.1));
    }
}
