use std::path::{Component, Path, PathBuf};

use tauri::ipc::Response;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

use crate::file_ops;
use crate::file_ops::check_file_accessible;
use crate::models::{ConversionParams, ConversionResult, FileInfo, ValidationResult};
use crate::sidecar;
use crate::validation;
use crate::validation::{format_file_size, validate_pdf_header};

/// Strips the Windows extended-length path prefix (`\\?\`) from a path.
///
/// Tauri's `resource_dir()` returns paths in extended-length form on Windows.
/// The Java launcher cannot resolve its own home directory from such a path and
/// crashes at startup with "jimage file name is null", so any path handed to
/// external processes must be normalized to a plain form first.
fn strip_extended_length_prefix(path: PathBuf) -> PathBuf {
    let path_str = path.to_string_lossy();

    match path_str.strip_prefix(r"\\?\") {
        // `\\?\UNC\server\share` maps back to `\\server\share`
        Some(rest) => match rest.strip_prefix(r"UNC\") {
            Some(unc_rest) => PathBuf::from(format!(r"\\{}", unc_rest)),
            None => PathBuf::from(rest),
        },
        None => path,
    }
}

/// Resolves the path to the bundled Python interpreter.
///
/// In production, the bundled Python is at `<resource_dir>/python/python.exe`.
/// In development mode (when the bundled path doesn't exist), falls back to
/// the system Python on PATH.
fn resolve_python_path(resource_dir: &Path) -> PathBuf {
    let bundled_python = resource_dir.join("python").join("python.exe");
    if bundled_python.exists() {
        bundled_python
    } else {
        // Development fallback: use system Python
        PathBuf::from("python")
    }
}

/// Resolves the path to the bundled Java Runtime Environment (JRE).
///
/// In production, the bundled JRE is at `<resource_dir>/jre`.
/// In development mode, falls back to the system JAVA_HOME environment variable,
/// or an empty path if neither is available (opendataloader-pdf may still work
/// if Java is on the system PATH).
fn resolve_jre_path(resource_dir: &Path) -> PathBuf {
    let bundled_jre = resource_dir.join("jre");
    if bundled_jre.exists() {
        bundled_jre
    } else {
        // Development fallback: use system JAVA_HOME if set
        match std::env::var("JAVA_HOME") {
            Ok(java_home) => PathBuf::from(java_home),
            Err(_) => PathBuf::new(),
        }
    }
}

const MAX_PDF_PREVIEW_BYTES: u64 = 250 * 1024 * 1024;
const MAX_MARKDOWN_PREVIEW_BYTES: u64 = 50 * 1024 * 1024;
const MAX_OUTPUT_ASSET_BYTES: u64 = 50 * 1024 * 1024;

fn read_bytes_limited(path: &Path, limit: u64, label: &str) -> Result<Response, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Failed to inspect {}: {}", label, error))?;
    if metadata.len() > limit {
        return Err(format!(
            "{} is too large to preview (maximum {} MB)",
            label,
            limit / 1024 / 1024
        ));
    }

    let bytes =
        std::fs::read(path).map_err(|error| format!("Failed to read {}: {}", label, error))?;
    Ok(Response::new(bytes))
}

fn resolve_output_asset(file_path: &Path, relative_path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative_path);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("Output asset path must be relative and cannot contain '..'".to_string());
    }

    let stem = file_path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "Cannot determine input PDF name".to_string())?;
    let expected_asset_dir = format!("{}_images", stem);
    let first_component = relative
        .components()
        .next()
        .and_then(|component| match component {
            Component::Normal(value) => value.to_str(),
            _ => None,
        })
        .ok_or_else(|| "Output asset path is empty".to_string())?;
    if !first_component.eq_ignore_ascii_case(&expected_asset_dir)
        && !first_component.eq_ignore_ascii_case("image")
    {
        return Err("Only generated Markdown image assets can be previewed".to_string());
    }

    let extension = relative
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
        return Err("Unsupported Markdown preview asset type".to_string());
    }

    let base_dir = file_path
        .parent()
        .ok_or_else(|| "Cannot determine parent directory of input file".to_string())?
        .canonicalize()
        .map_err(|error| format!("Cannot resolve input directory: {}", error))?;
    let asset_path = base_dir
        .join(relative)
        .canonicalize()
        .map_err(|error| format!("Cannot resolve Markdown preview asset: {}", error))?;

    if !asset_path.starts_with(&base_dir) {
        return Err("Markdown preview asset is outside the PDF directory".to_string());
    }

    Ok(asset_path)
}

/// Opens a native file dialog to select a PDF file, validates it, and returns file info.
#[tauri::command]
pub async fn select_pdf_file(app: tauri::AppHandle) -> Result<Option<FileInfo>, String> {
    // Open native file dialog filtered to PDF files
    let file_path = app
        .dialog()
        .file()
        .add_filter("PDF Files", &["pdf"])
        .blocking_pick_file();

    // Handle user cancellation
    let file_path = match file_path {
        Some(fp) => fp,
        None => return Ok(None),
    };

    // Convert FilePath to PathBuf
    let path: PathBuf = match file_path {
        tauri_plugin_dialog::FilePath::Path(p) => p,
        tauri_plugin_dialog::FilePath::Url(url) => url
            .to_file_path()
            .map_err(|_| "Failed to convert file URL to path".to_string())?,
    };

    // Check file accessibility (exists, is a file, and is readable)
    check_file_accessible(&path)?;

    // Validate PDF header
    let is_valid_pdf = validate_pdf_header(&path)?;
    if !is_valid_pdf {
        return Err("Not a recognized PDF format".to_string());
    }

    // Get file metadata
    let metadata =
        std::fs::metadata(&path).map_err(|e| format!("Failed to read file metadata: {}", e))?;
    let size = metadata.len();
    let size_formatted = format_file_size(size);

    // Get file name
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.pdf")
        .to_string();

    // Get the full path as a string
    let path_str = path.to_string_lossy().to_string();

    Ok(Some(FileInfo {
        name,
        size,
        size_formatted,
        page_count: None,
        path: path_str,
    }))
}

/// Checks whether the Markdown file beside the selected PDF already exists.
#[tauri::command]
pub fn check_output_file_exists(file_path: String) -> Result<bool, String> {
    let output_path = file_ops::markdown_output_path(Path::new(&file_path))?;
    Ok(output_path.is_file())
}

/// Returns the selected PDF as an optimized raw IPC response for the workspace viewer.
#[tauri::command]
pub fn read_pdf_preview(file_path: String) -> Result<Response, String> {
    let path = Path::new(&file_path);
    check_file_accessible(path)?;
    if !validate_pdf_header(path)? {
        return Err("Not a recognized PDF format".to_string());
    }
    read_bytes_limited(path, MAX_PDF_PREVIEW_BYTES, "PDF")
}

/// Reads the generated Markdown beside the selected PDF.
#[tauri::command]
pub fn read_markdown_output(file_path: String) -> Result<String, String> {
    let pdf_path = Path::new(&file_path);
    check_file_accessible(pdf_path)?;
    if !validate_pdf_header(pdf_path)? {
        return Err("Not a recognized PDF format".to_string());
    }
    let markdown_path = file_ops::markdown_output_path(pdf_path)?;
    check_file_accessible(&markdown_path)?;

    let metadata = std::fs::metadata(&markdown_path)
        .map_err(|error| format!("Failed to inspect Markdown output: {}", error))?;
    if metadata.len() > MAX_MARKDOWN_PREVIEW_BYTES {
        return Err(format!(
            "Markdown output is too large to preview (maximum {} MB)",
            MAX_MARKDOWN_PREVIEW_BYTES / 1024 / 1024
        ));
    }

    std::fs::read_to_string(&markdown_path)
        .map_err(|error| format!("Failed to read Markdown output: {}", error))
}

/// Saves edited Markdown back to the generated sibling file.
#[tauri::command]
pub fn save_markdown_output(file_path: String, markdown: String) -> Result<(), String> {
    let pdf_path = Path::new(&file_path);
    check_file_accessible(pdf_path)?;
    if !validate_pdf_header(pdf_path)? {
        return Err("Not a recognized PDF format".to_string());
    }
    if markdown.len() as u64 > MAX_MARKDOWN_PREVIEW_BYTES {
        return Err(format!(
            "Markdown output is too large to save (maximum {} MB)",
            MAX_MARKDOWN_PREVIEW_BYTES / 1024 / 1024
        ));
    }

    let markdown_path = file_ops::markdown_output_path(pdf_path)?;
    check_file_accessible(&markdown_path)?;
    std::fs::write(&markdown_path, markdown)
        .map_err(|error| format!("Failed to save Markdown output: {}", error))
}

/// Reads a generated image referenced by the Markdown preview.
#[tauri::command]
pub fn read_output_asset(file_path: String, relative_path: String) -> Result<Response, String> {
    let pdf_path = Path::new(&file_path);
    check_file_accessible(pdf_path)?;
    let asset_path = resolve_output_asset(pdf_path, &relative_path)?;
    read_bytes_limited(&asset_path, MAX_OUTPUT_ASSET_BYTES, "Markdown image")
}

/// Orchestrates the full PDF conversion workflow.
///
/// 1. Validates conversion parameters and input PDF
/// 2. Protects an existing sibling Markdown file from unconfirmed overwrite
/// 3. Spawns the Python sidecar and streams progress events
/// 4. Returns a `ConversionResult` with success/failure and Markdown path
#[tauri::command]
pub async fn start_conversion(
    app: tauri::AppHandle,
    params: ConversionParams,
) -> Result<ConversionResult, String> {
    // 1. Validate page range (if provided)
    if let Some(ref page_range) = params.page_range {
        if !page_range.trim().is_empty() {
            // Use u32::MAX as placeholder max_pages since we don't have the page count here.
            // Real page-count validation was already done in the frontend via validate_page_range.
            validation::parse_page_range(page_range, u32::MAX)?;
        }
    }

    // Revalidate the input at the trust boundary; frontend state is not trusted.
    let file_path = Path::new(&params.file_path);
    check_file_accessible(file_path)?;
    if !validate_pdf_header(file_path)? {
        return Err("Not a recognized PDF format".to_string());
    }

    // 2. Markdown is written beside the source PDF with the same file stem.
    let output_path = file_ops::markdown_output_path(file_path)?;

    // 3. Never overwrite the sibling Markdown file without explicit confirmation.
    if output_path.is_file() && !params.overwrite {
        return Err(
            "Markdown output already exists. Confirm overwrite before converting.".to_string(),
        );
    }

    // 6. Resolve resource directory for bundled runtime paths.
    //    Normalized to a plain path: the bundled JVM cannot start from a
    //    `\\?\` extended-length path.
    let resource_dir = strip_extended_length_prefix(
        app.path()
            .resource_dir()
            .map_err(|e| format!("Cannot resolve resource directory: {}", e))?,
    );

    // 7. Resolve sidecar script path
    let sidecar_path = resource_dir.join("sidecar").join("converter.py");

    // 8. Resolve bundled Python interpreter (falls back to system Python in dev)
    let python_path = resolve_python_path(&resource_dir);

    // 9. Resolve bundled JRE path (falls back to system JAVA_HOME in dev)
    let jre_path = resolve_jre_path(&resource_dir);

    // OCR model downloads are stored in app-local data so subsequent OCR runs
    // can work offline without writing into the installation directory.
    let ocr_cache_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Cannot resolve OCR cache directory: {}", e))?
        .join("ocr-models");
    std::fs::create_dir_all(&ocr_cache_dir)
        .map_err(|e| format!("Cannot create OCR cache directory: {}", e))?;

    // Process creation, pipe reads, and wait() are blocking operations. Keep them
    // off Tauri's async worker so a long conversion cannot stall other commands.
    tauri::async_runtime::spawn_blocking(move || {
        // 10. Spawn converter sidecar with resolved paths
        let mut child = sidecar::spawn_converter(
            &params,
            &sidecar_path,
            &python_path,
            &jre_path,
            &ocr_cache_dir,
        )?;

        // 11. Drain stderr on a background thread (prevents the child from blocking
        //     on a full pipe, and captures diagnostics for failure reporting)
        let stderr_handle = sidecar::capture_stderr(&mut child);

        // 12. Stream output and collect progress messages
        let stream_result = sidecar::stream_output(&mut child, &app);

        // 13. Wait for process to exit and get exit code
        let exit_status = child
            .wait()
            .map_err(|e| format!("Failed to wait for converter process: {}", e))?;
        let exit_code = exit_status.code().unwrap_or(1);

        // 14. Collect whatever the sidecar wrote to stderr
        let stderr_text = stderr_handle
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default();

        // 15. Combine protocol output with the real process exit status.
        Ok(sidecar::finalize_conversion_result(
            stream_result,
            exit_code,
            &stderr_text,
        ))
    })
    .await
    .map_err(|error| format!("Conversion task failed: {}", error))?
}

/// Validates a page range string for real-time frontend validation.
///
/// Treats empty/whitespace-only input as valid (meaning "all pages").
/// Returns a `ValidationResult` indicating whether the input is valid.
#[tauri::command]
pub fn validate_page_range(range: String, max_pages: u32) -> ValidationResult {
    if range.trim().is_empty() {
        return ValidationResult {
            valid: true,
            error: None,
        };
    }
    match validation::parse_page_range(&range, max_pages) {
        Ok(_) => ValidationResult {
            valid: true,
            error: None,
        },
        Err(e) => ValidationResult {
            valid: false,
            error: Some(e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_extended_length_prefix_drive_path() {
        let input = PathBuf::from(r"\\?\D:\MyCodes\pdftomd\src-tauri\target\debug");
        assert_eq!(
            strip_extended_length_prefix(input),
            PathBuf::from(r"D:\MyCodes\pdftomd\src-tauri\target\debug")
        );
    }

    #[test]
    fn test_strip_extended_length_prefix_unc_path() {
        let input = PathBuf::from(r"\\?\UNC\server\share\app");
        assert_eq!(
            strip_extended_length_prefix(input),
            PathBuf::from(r"\\server\share\app")
        );
    }

    #[test]
    fn test_strip_extended_length_prefix_leaves_plain_path_unchanged() {
        let input = PathBuf::from(r"D:\MyCodes\pdftomd");
        assert_eq!(strip_extended_length_prefix(input.clone()), input);
    }

    #[test]
    fn test_strip_extended_length_prefix_leaves_relative_path_unchanged() {
        let input = PathBuf::from("target/debug");
        assert_eq!(strip_extended_length_prefix(input.clone()), input);
    }

    #[test]
    fn test_resolve_output_asset_rejects_parent_traversal() {
        let result = resolve_output_asset(Path::new(r"C:\docs\input.pdf"), "../secret.png");
        assert!(result.is_err());
    }

    #[test]
    fn test_resolve_output_asset_rejects_unrelated_directory() {
        let result = resolve_output_asset(Path::new(r"C:\docs\input.pdf"), "other/image.png");
        assert!(result.is_err());
    }

    #[test]
    fn test_resolve_output_asset_accepts_generated_stem_directory() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "pdftomd-output-asset-{}-{}",
            std::process::id(),
            unique
        ));
        let asset_dir = root.join("input_images");
        let pdf_path = root.join("input.pdf");
        let asset_path = asset_dir.join("chart.png");
        std::fs::create_dir_all(&asset_dir).expect("asset directory should be created");
        std::fs::write(&pdf_path, b"%PDF-1.7").expect("fixture PDF should be written");
        std::fs::write(&asset_path, b"png").expect("fixture image should be written");

        let resolved = resolve_output_asset(&pdf_path, "input_images/chart.png")
            .expect("generated image should resolve");
        assert_eq!(
            resolved,
            asset_path
                .canonicalize()
                .expect("fixture image should canonicalize")
        );

        std::fs::remove_dir_all(root).expect("fixture directory should be removed");
    }

    #[test]
    fn test_save_markdown_output_updates_generated_sibling() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "pdftomd-save-markdown-{}-{}",
            std::process::id(),
            unique
        ));
        let pdf_path = root.join("input.pdf");
        let markdown_path = root.join("input.md");
        std::fs::create_dir_all(&root).expect("fixture directory should be created");
        std::fs::write(&pdf_path, b"%PDF-1.7").expect("fixture PDF should be written");
        std::fs::write(&markdown_path, "# Old").expect("fixture Markdown should be written");

        save_markdown_output(
            pdf_path.to_string_lossy().into_owned(),
            "# Edited\n".to_string(),
        )
        .expect("edited Markdown should save");

        assert_eq!(
            std::fs::read_to_string(&markdown_path).expect("saved Markdown should be readable"),
            "# Edited\n"
        );
        std::fs::remove_dir_all(root).expect("fixture directory should be removed");
    }
}
