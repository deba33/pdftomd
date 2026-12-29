//! Locating and binding the PDFium shared library.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use pdfium_render::prelude::*;

use crate::model::ConvertError;

/// Folders searched for `pdfium.dll`, in order.
fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("PDFTOMD_PDFIUM_DIR") {
        dirs.push(PathBuf::from(dir));
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(exe_dir.join("pdfium"));
        dirs.push(exe_dir);
    }
    // Development checkout: <workspace>/vendor/pdfium/bin
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    dirs.push(workspace.join("vendor").join("pdfium").join("bin"));
    dirs
}

/// Returns a PDFium instance, binding the library on first use.
///
/// The bindings are process-global; each thread that works with PDFs creates
/// its own [`Pdfium`] value, which is cheap once the library is bound.
pub fn pdfium() -> Result<Pdfium> {
    let mut last_error = None;
    for dir in candidate_dirs() {
        let path = Pdfium::pdfium_platform_library_name_at_path(&dir);
        if !path.exists() {
            continue;
        }
        match Pdfium::bind_to_library(&path) {
            Ok(bindings) => return Ok(Pdfium::new(bindings)),
            Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => return Ok(Pdfium::default()),
            Err(err) => last_error = Some(anyhow!("{err:?}").context(format!("loading {}", path.display()))),
        }
    }
    match Pdfium::bind_to_system_library() {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(err) => Err(last_error.unwrap_or_else(|| anyhow!("{err:?}"))).context(
            "PDFium library not found; run scripts\\fetch-pdfium.ps1 or place pdfium.dll beside the executable",
        ),
    }
}

/// Opens a document, mapping PDFium's password error to [`ConvertError::PasswordRequired`].
pub fn open_document<'a>(
    pdfium: &'a Pdfium,
    path: &Path,
    password: Option<&str>,
) -> Result<PdfDocument<'a>, ConvertError> {
    let password = password.filter(|p| !p.is_empty());
    pdfium.load_pdf_from_file(path, password).map_err(|err| match err {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => ConvertError::PasswordRequired,
        other => ConvertError::Other(anyhow!("{other:?}").context(format!("opening {}", path.display()))),
    })
}
