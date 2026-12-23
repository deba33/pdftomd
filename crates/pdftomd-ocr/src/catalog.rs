//! The model packs the app can download, pinned to exact revisions.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pack {
    /// Text detection and recognition: needed to read scanned pages.
    Text,
    /// Layout regions and table structure.
    Layout,
    /// Formula to LaTeX.
    Math,
}

impl Pack {
    pub const ALL: [Pack; 3] = [Pack::Text, Pack::Layout, Pack::Math];
}

#[derive(Debug, Clone, Copy)]
pub struct ModelFile {
    /// Path under the models folder.
    pub path: &'static str,
    pub url: &'static str,
    pub size: u64,
    /// SHA-256 of the file, when the host publishes it.
    pub sha256: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct PackInfo {
    pub pack: Pack,
    pub title: &'static str,
    pub models: &'static str,
    pub files: &'static [ModelFile],
}

impl PackInfo {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

const TEXT_FILES: &[ModelFile] = &[
    ModelFile {
        path: "PP-OCRv6_small_det/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_det_onnx/resolve/28fe5895c24fd108c19eb3e8479f4ab385fbfc62/inference.onnx",
        size: 9_880_512,
        sha256: Some("d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e"),
    },
    ModelFile {
        path: "PP-OCRv6_small_det/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_det_onnx/resolve/28fe5895c24fd108c19eb3e8479f4ab385fbfc62/inference.yml",
        size: 885,
        sha256: None,
    },
    ModelFile {
        path: "PP-OCRv6_small_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513/inference.onnx",
        size: 21_159_378,
        sha256: Some("5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634"),
    },
    ModelFile {
        path: "PP-OCRv6_small_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513/inference.yml",
        size: 150_579,
        sha256: None,
    },
];

const LAYOUT_FILES: &[ModelFile] = &[
    ModelFile {
        path: "PP-DocLayout_plus-L/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/PP-DocLayout_plus-L_onnx/resolve/feb74619326f634e0e883218598096a3733ad9f7/inference.onnx",
        size: 129_736_329,
        sha256: Some("77afb2caa74dd13240d087d2eced91d7fcd2caebd16006a0a66162fc8707ff0e"),
    },
    ModelFile {
        path: "PP-DocLayout_plus-L/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/PP-DocLayout_plus-L_onnx/resolve/feb74619326f634e0e883218598096a3733ad9f7/inference.yml",
        size: 1_838,
        sha256: None,
    },
    ModelFile {
        path: "SLANet_plus/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/SLANet_plus_onnx/resolve/7dbe640e127602bf506815e822c09758de73c482/inference.onnx",
        size: 7_782_138,
        sha256: Some("7790c0c13ce064782c9d22ebeb16b4da8216f83d3ba576da962c106ef58386da"),
    },
    ModelFile {
        path: "SLANet_plus/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/SLANet_plus_onnx/resolve/7dbe640e127602bf506815e822c09758de73c482/inference.yml",
        size: 2_035,
        sha256: None,
    },
];

const MATH_FILES: &[ModelFile] = &[
    ModelFile {
        path: "pix2text-mfr-1.5/encoder_model.onnx",
        url: "https://huggingface.co/breezedeus/pix2text-mfr-1.5/resolve/1cef9f0bdcd6a4c63df7de1311fb0894593340cc/encoder_model.onnx",
        size: 87_510_770,
        sha256: Some("080a3f660f08bc9ebcacdd96e34be6b6400f8c7e62d7cd0dd8251badc37f610b"),
    },
    ModelFile {
        path: "pix2text-mfr-1.5/decoder_model.onnx",
        url: "https://huggingface.co/breezedeus/pix2text-mfr-1.5/resolve/1cef9f0bdcd6a4c63df7de1311fb0894593340cc/decoder_model.onnx",
        size: 32_026_253,
        sha256: Some("917deb98e91a0453c5f234f58a0f32f9fb037de8527c7eb4ed394daf9e692f2a"),
    },
    ModelFile {
        path: "pix2text-mfr-1.5/tokenizer.json",
        url: "https://huggingface.co/breezedeus/pix2text-mfr-1.5/resolve/1cef9f0bdcd6a4c63df7de1311fb0894593340cc/tokenizer.json",
        size: 113_168,
        sha256: None,
    },
];

pub const PACKS: [PackInfo; 3] = [
    PackInfo { pack: Pack::Text, title: "Text recognition", models: "PP-OCRv6 small", files: TEXT_FILES },
    PackInfo {
        pack: Pack::Layout,
        title: "Layout and tables",
        models: "PP-DocLayout_plus-L, SLANet_plus",
        files: LAYOUT_FILES,
    },
    PackInfo { pack: Pack::Math, title: "Math formulas", models: "pix2text-mfr 1.5", files: MATH_FILES },
];

pub fn pack_info(pack: Pack) -> &'static PackInfo {
    PACKS.iter().find(|p| p.pack == pack).expect("every pack is listed")
}

/// Where models are stored: `PDFTOMD_MODELS_DIR`, else `%LOCALAPPDATA%\PDF2MD\models`.
pub fn models_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PDFTOMD_MODELS_DIR") {
        return PathBuf::from(dir);
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("PDF2MD").join("models")
}

/// A pack counts as installed when every file is present with the right size.
pub fn is_installed(dir: &Path, pack: Pack) -> bool {
    pack_info(pack).files.iter().all(|f| std::fs::metadata(dir.join(f.path)).is_ok_and(|m| m.len() == f.size))
}

pub fn installed_packs(dir: &Path) -> Vec<Pack> {
    Pack::ALL.into_iter().filter(|p| is_installed(dir, *p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_consistent() {
        for info in PACKS {
            assert!(!info.files.is_empty());
            for f in info.files {
                assert!(f.url.starts_with("https://huggingface.co/"), "{}", f.url);
                assert!(f.url.ends_with(f.path.rsplit('/').next().unwrap()), "{}", f.url);
                assert!(f.size > 0);
                if let Some(h) = f.sha256 {
                    assert_eq!(h.len(), 64);
                }
            }
        }
        assert!(pack_info(Pack::Text).size() < 40_000_000);
    }

    #[test]
    fn missing_pack_is_not_installed() {
        let dir = std::env::temp_dir().join("pdftomd-no-models-here");
        assert!(!is_installed(&dir, Pack::Text));
        assert!(installed_packs(&dir).is_empty());
    }
}
