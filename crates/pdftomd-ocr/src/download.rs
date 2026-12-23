//! Downloading model packs with progress, verification and cancellation.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

use crate::catalog::{ModelFile, Pack, pack_info};

/// Progress of a pack download.
#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub pack: Pack,
    /// Index of the file being downloaded and the number of files.
    pub file: (usize, usize),
    pub downloaded: u64,
    pub total: u64,
}

/// Downloads every missing file of `pack` into `dir`. Files are written to a
/// `.part` file, verified, then renamed, so an interrupted download never
/// leaves a broken model in place.
pub fn download_pack(
    dir: &Path,
    pack: Pack,
    cancel: &AtomicBool,
    mut progress: impl FnMut(DownloadProgress),
) -> Result<()> {
    let info = pack_info(pack);
    let total = info.size();
    let mut done: u64 = 0;
    for (index, file) in info.files.iter().enumerate() {
        let target = dir.join(file.path);
        if fs::metadata(&target).is_ok_and(|m| m.len() == file.size) {
            done += file.size;
            progress(DownloadProgress { pack, file: (index, info.files.len()), downloaded: done, total });
            continue;
        }
        let base = done;
        download_file(file, &target, cancel, |bytes| {
            progress(DownloadProgress { pack, file: (index, info.files.len()), downloaded: base + bytes, total });
        })
        .with_context(|| format!("downloading {}", file.path))?;
        done += file.size;
    }
    Ok(())
}

fn download_file(file: &ModelFile, target: &Path, cancel: &AtomicBool, mut progress: impl FnMut(u64)) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = target.with_extension(format!(
        "{}.part",
        target.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()
    ));

    let mut response = ureq::get(file.url).call().context("request failed")?;
    let mut reader = response.body_mut().with_config().limit(file.size + 1024).reader();
    let mut out = File::create(&part).with_context(|| format!("creating {}", part.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    let mut written: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(out);
            let _ = fs::remove_file(&part);
            bail!("download cancelled");
        }
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        out.write_all(&buffer[..n])?;
        hasher.update(&buffer[..n]);
        written += n as u64;
        progress(written);
    }
    out.flush()?;
    drop(out);

    verify(file, written, &hex(&hasher.finalize())).inspect_err(|_| {
        let _ = fs::remove_file(&part);
    })?;
    fs::rename(&part, target).with_context(|| format!("moving {} into place", target.display()))?;
    Ok(())
}

fn verify(file: &ModelFile, written: u64, sha256: &str) -> Result<()> {
    if written != file.size {
        bail!("expected {} bytes, received {written}", file.size);
    }
    if let Some(expected) = file.sha256
        && expected != sha256
    {
        bail!("checksum mismatch (expected {expected}, got {sha256})");
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: ModelFile = ModelFile {
        path: "x/model.onnx",
        url: "https://example.invalid/model.onnx",
        size: 3,
        sha256: Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
    };

    #[test]
    fn verification_checks_size_and_hash() {
        let sha = hex(&Sha256::digest(b"abc"));
        assert!(verify(&FILE, 3, &sha).is_ok());
        assert!(verify(&FILE, 2, &sha).is_err());
        assert!(verify(&FILE, 3, &hex(&Sha256::digest(b"abd"))).is_err());
    }
}
