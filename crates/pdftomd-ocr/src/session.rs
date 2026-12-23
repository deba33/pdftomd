//! ONNX Runtime sessions and small tensor helpers.

use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context, Result, anyhow};
use image::RgbImage;
use ort::environment::Environment;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;

use crate::device::{Acceleration, Device, wants_gpu};

fn environment() -> Result<&'static Environment> {
    static ENV: OnceLock<Environment> = OnceLock::new();
    if let Some(env) = ENV.get() {
        return Ok(env);
    }
    let env = ort::init().with_name("pdftomd").build().map_err(|e| anyhow!("{e}"))?;
    Ok(ENV.get_or_init(|| env))
}

/// Loads a model for CPU inference.
pub fn load(path: &Path) -> Result<Session> {
    load_on(path, Acceleration::CpuOnly).map(|(session, _)| session)
}

/// Loads a model on the GPU (DirectML) when `acceleration` allows it and a GPU
/// is present, falling back to the CPU if the GPU session can't be created.
pub fn load_on(path: &Path, acceleration: Acceleration) -> Result<(Session, Device)> {
    if wants_gpu(acceleration) {
        match load_gpu(path) {
            Ok(session) => return Ok((session, Device::Gpu)),
            Err(err) => eprintln!("GPU unavailable for {}, using the CPU: {err:#}", path.display()),
        }
    }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
    let session = Session::builder(environment()?)
        .map_err(|e| anyhow!("{e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(threads)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(path)
        .map_err(|e| anyhow!("{e}"))
        .with_context(|| format!("loading {}", path.display()))?;
    Ok((session, Device::Cpu))
}

#[cfg(windows)]
fn load_gpu(path: &Path) -> Result<Session> {
    use ort::ep::DirectML;
    use ort::ep::directml::PerformancePreference;

    let dml = DirectML::default()
        .with_performance_preference(PerformancePreference::HighPerformance)
        .build()
        .error_on_failure();
    // DirectML needs sequential execution without memory patterns.
    Session::builder(environment()?)
        .map_err(|e| anyhow!("{e}"))?
        .with_execution_providers([dml])
        .map_err(|e| anyhow!("{e}"))?
        .with_memory_pattern(false)
        .map_err(|e| anyhow!("{e}"))?
        .with_parallel_execution(false)
        .map_err(|e| anyhow!("{e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(path)
        .map_err(|e| anyhow!("{e}"))
        .with_context(|| format!("loading {} on the GPU", path.display()))
}

#[cfg(not(windows))]
fn load_gpu(_path: &Path) -> Result<Session> {
    Err(anyhow!("GPU acceleration is only available on Windows"))
}

/// Writes `image` into a CHW `f32` buffer of `width` × `height` (the image is
/// placed at the top-left; the rest keeps `pad`). Each channel is
/// `(value / 255 - mean) / std`; `bgr` swaps the channel order.
pub fn to_chw(
    image: &RgbImage,
    width: usize,
    height: usize,
    mean: [f32; 3],
    std: [f32; 3],
    bgr: bool,
    pad: f32,
) -> Vec<f32> {
    let plane = width * height;
    let mut out = vec![pad; 3 * plane];
    let (w, h) = (image.width() as usize, image.height() as usize);
    for y in 0..h.min(height) {
        for x in 0..w.min(width) {
            let px = image.get_pixel(x as u32, y as u32).0;
            for c in 0..3 {
                let src = if bgr { px[2 - c] } else { px[c] };
                out[c * plane + y * width + x] = (src as f32 / 255.0 - mean[c]) / std[c];
            }
        }
    }
    out
}

/// Reads a YAML `character_dict` list, which may hold numbers or `~`.
pub fn yaml_dict(yaml: &serde_yaml::Value, section: &str) -> Result<Vec<String>> {
    let list = yaml
        .get(section)
        .and_then(|p| p.get("character_dict"))
        .and_then(|d| d.as_sequence())
        .ok_or_else(|| anyhow!("{section}.character_dict missing"))?;
    Ok(list
        .iter()
        .map(|v| match v {
            serde_yaml::Value::String(s) => s.clone(),
            serde_yaml::Value::Number(n) => n.to_string(),
            serde_yaml::Value::Bool(b) => b.to_string(),
            serde_yaml::Value::Null => "~".to_string(),
            other => serde_yaml::to_string(other).unwrap_or_default().trim().to_string(),
        })
        .collect())
}

pub fn read_yaml(path: &Path) -> Result<serde_yaml::Value> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_yaml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chw_layout_and_normalisation() {
        let mut img = RgbImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgb([255, 0, 0]));
        img.put_pixel(1, 0, image::Rgb([0, 0, 255]));
        let out = to_chw(&img, 3, 1, [0.0; 3], [1.0; 3], true, -1.0);
        // B plane, G plane, R plane; third column is padding.
        assert_eq!(out, vec![0.0, 1.0, -1.0, 0.0, 0.0, -1.0, 1.0, 0.0, -1.0]);
    }

    #[test]
    fn dictionary_entries_keep_their_text() {
        let yaml: serde_yaml::Value =
            serde_yaml::from_str("PostProcess:\n  character_dict:\n  - '0'\n  - 1\n  - ~\n  - a\n  - ' '\n").unwrap();
        assert_eq!(yaml_dict(&yaml, "PostProcess").unwrap(), vec!["0", "1", "~", "a", " "]);
    }
}
