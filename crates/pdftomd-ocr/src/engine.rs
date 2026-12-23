//! The [`OcrEngine`]: loads installed models on first use and implements the
//! core crate's `PageAnalyzer`. Models run on the GPU through DirectML when
//! one is available (and allowed); a model that fails on the GPU is reloaded
//! on the CPU and the call retried.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use image::RgbImage;
use pdftomd_core::analysis::{PageAnalyzer, Region, TableStructure, TextLine};

use crate::catalog::{Pack, is_installed};
use crate::det::TextDetector;
use crate::device::{Acceleration, Device, gpu_name};
use crate::formula::FormulaRecognizer;
use crate::layout::LayoutDetector;
use crate::rec::TextRecognizer;
use crate::session::{read_yaml, yaml_dict};
use crate::table::TableRecognizer;

/// Lines read with less confidence than this are dropped as noise.
const MIN_CONFIDENCE: f32 = 0.5;

pub struct OcrEngine {
    dir: PathBuf,
    acceleration: Acceleration,
    text: bool,
    layout: bool,
    math: bool,
    det: Option<TextDetector>,
    rec: Option<TextRecognizer>,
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

    fn read_text_once(&mut self, image: &RgbImage) -> Result<Vec<TextLine>> {
        let (det, rec) = self.text_models()?;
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
        let texts = rec.recognize(&crops)?;
        Ok(boxes
            .into_iter()
            .zip(texts)
            .filter(|(_, (text, conf))| *conf >= MIN_CONFIDENCE && !text.trim().is_empty())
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

    fn read_text(&mut self, image: &RgbImage) -> Result<Vec<TextLine>> {
        self.with_cpu_fallback(|e| e.read_text_once(image))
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
