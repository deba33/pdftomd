use std::path::{Path, PathBuf};

use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

use crate::file_ops;
use crate::file_ops::check_file_accessible;
use crate::models::{ConversionParams, ConversionResult, FileInfo, ValidationResult};
use crate::sidecar;
use crate::validation;
use crate::validation::{format_file_size, validate_pdf_header};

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

/// Opens a native file dialog to select a PDF file, validates it, and returns file info.
#[tauri::command]
pub async fn select_pdf_file(app: tauri::AppHandle) -> Result<FileInfo, String> {
    // Open native file dialog filtered to PDF files
    let file_path = app
        .dialog()
        .file()
        .add_filter("PDF Files", &["pdf"])
        .blocking_pick_file();

    // Handle user cancellation
    let file_path = match file_path {
        Some(fp) => fp,
        None => return Err("No file selected".to_string()),
    };

    // Convert FilePath to PathBuf
    let path: PathBuf = match file_path {
        tauri_plugin_dialog::FilePath::Path(p) => p,
        tauri_plugin_dialog::FilePath::Url(url) => {
            url.to_file_path()
                .map_err(|_| "Failed to convert file URL to path".to_string())?
        }
    };

    // Check file accessibility (exists, is a file, and is readable)
    check_file_accessible(&path)?;

    // Validate PDF header
    let is_valid_pdf = validate_pdf_header(&path)?;
    if !is_valid_pdf {
        return Err("Not a recognized PDF format".to_string());
    }

    // Get file metadata
    let metadata = std::fs::metadata(&path)
        .map_err(|e| format!("Failed to read file metadata: {}", e))?;
    let size = metadata.len();
    let size_formatted = format_file_size(size);

    // Get file name
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.pdf")
        .to_string();

    // Get the full path as a string
    let path_str = path.to_str().unwrap_or("").to_string();

    Ok(FileInfo {
        name,
        size,
        size_formatted,
        page_count: 0, // Placeholder — actual page count requires the Python sidecar
        path: path_str,
    })
}

/// Orchestrates the full PDF conversion workflow.
///
/// 1. Validates page range and output folder name
/// 2. Creates the output folder structure
/// 3. Spawns the Python sidecar converter process
/// 4. Streams progress output to the frontend via Tauri events
/// 5. Returns a `ConversionResult` with success/failure and output path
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

    // 2. Validate output folder name
    validation::validate_folder_name(&params.output_folder_name)?;

    // 3. Determine base path (parent directory of the source PDF)
    let file_path = Path::new(&params.file_path);
    let base_path = file_path
        .parent()
        .ok_or_else(|| "Cannot determine parent directory of input file".to_string())?;

    // 4. Check if output folder already exists (overwrite confirmation)
    //    The frontend handles the overwrite confirmation dialog before invoking this command.
    //    If the folder exists, we proceed with overwrite (create_output_structure is idempotent).
    let _output_folder_path = base_path.join(&params.output_folder_name);

    // 5. Create output folder structure (output folder + image subfolder)
    let _output_folder =
        file_ops::create_output_structure(base_path, &params.output_folder_name)?;

    // 6. Resolve resource directory for bundled runtime paths
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|e| format!("Cannot resolve resource directory: {}", e))?;

    // 7. Resolve sidecar script path
    let sidecar_path = resource_dir.join("sidecar").join("converter.py");

    // 8. Resolve bundled Python interpreter (falls back to system Python in dev)
    let python_path = resolve_python_path(&resource_dir);

    // 9. Resolve bundled JRE path (falls back to system JAVA_HOME in dev)
    let jre_path = resolve_jre_path(&resource_dir);

    // 10. Spawn converter sidecar with resolved paths
    let mut child = sidecar::spawn_converter(&params, &sidecar_path, &python_path, &jre_path)?;

    // 11. Stream output and collect progress messages
    let stream_result = sidecar::stream_output(&mut child, &app);

    // 12. Wait for process to exit and get exit code
    let exit_status = child
        .wait()
        .map_err(|e| format!("Failed to wait for converter process: {}", e))?;
    let exit_code = exit_status.code().unwrap_or(1);

    // 13. Determine result based on stream output and exit code
    match stream_result {
        Ok(Some(output_path)) => Ok(sidecar::handle_exit(0, Some(output_path))),
        Ok(None) => Ok(sidecar::handle_exit(exit_code, None)),
        Err(error_msg) => Ok(ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some(error_msg),
        }),
    }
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

/// Validates an output folder name for real-time frontend validation.
///
/// Checks for Windows-invalid characters and length constraints.
/// Returns a `ValidationResult` indicating whether the name is valid.
#[tauri::command]
pub fn validate_output_folder(name: String) -> ValidationResult {
    match validation::validate_folder_name(&name) {
        Ok(()) => ValidationResult {
            valid: true,
            error: None,
        },
        Err(e) => ValidationResult {
            valid: false,
            error: Some(e),
        },
    }
}
