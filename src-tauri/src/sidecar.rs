use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tauri::Emitter;

use crate::models::{
    ConversionParams, ConversionProgress, ConversionResult, ImageFormat, LogLevel, OcrMode,
    ReadingOrder,
};

/// Converts an `ImageFormat` enum variant to its CLI string representation.
fn image_format_to_str(format: &ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpeg",
    }
}

fn reading_order_to_str(reading_order: &ReadingOrder) -> &'static str {
    match reading_order {
        ReadingOrder::Xycut => "xycut",
        ReadingOrder::Off => "off",
    }
}

fn ocr_mode_to_str(ocr_mode: &OcrMode) -> &'static str {
    match ocr_mode {
        OcrMode::Auto => "auto",
        OcrMode::Always => "always",
        OcrMode::Off => "off",
    }
}

fn build_converter_args(
    params: &ConversionParams,
    output_dir: &Path,
    ocr_cache_dir: &Path,
) -> Vec<String> {
    let mut args = vec![
        "--input".to_string(),
        params.file_path.clone(),
        "--output-dir".to_string(),
        output_dir.to_string_lossy().to_string(),
    ];

    if let Some(ref page_range) = params.page_range {
        args.push("--pages".to_string());
        args.push(page_range.clone());
    }

    args.push("--image-format".to_string());
    args.push(image_format_to_str(&params.image_format).to_string());
    args.push("--reading-order".to_string());
    args.push(reading_order_to_str(&params.reading_order).to_string());
    args.push("--ocr-mode".to_string());
    args.push(ocr_mode_to_str(&params.ocr_mode).to_string());
    args.push("--ocr-cache-dir".to_string());
    args.push(ocr_cache_dir.to_string_lossy().to_string());
    args
}

/// Spawns the Python converter sidecar process with CLI arguments constructed
/// from the given `ConversionParams`.
///
/// The sidecar is spawned with stdout and stderr piped so the caller can
/// read progress output and error messages from the child process.
///
/// # Arguments
/// * `params` - Conversion parameters specifying input file, pages, images, etc.
/// * `sidecar_path` - Path to the Python converter script.
/// * `python_path` - Path to the Python interpreter (bundled or system fallback).
/// * `jre_path` - Path to the bundled JRE directory (set as JAVA_HOME for opendataloader-pdf).
///
/// # Returns
/// A `Child` process handle on success, or an error message string on failure.
pub fn spawn_converter(
    params: &ConversionParams,
    sidecar_path: &Path,
    python_path: &Path,
    jre_path: &Path,
    ocr_cache_dir: &Path,
) -> Result<Child, String> {
    if !sidecar_path.is_file() {
        return Err(format!(
            "Converter script was not found: {}",
            sidecar_path.display()
        ));
    }

    let file_path = Path::new(&params.file_path);

    // Markdown and extracted image assets are written beside the source PDF.
    let output_dir = file_path
        .parent()
        .ok_or_else(|| "Cannot determine parent directory of input file".to_string())?;

    let args = build_converter_args(params, output_dir, ocr_cache_dir);
    let mut command = Command::new(python_path);
    command.arg(sidecar_path).args(&args);

    // Keep the password out of the process command line.
    if let Some(password) = params.password.as_deref() {
        command.env("PDFTOMD_PASSWORD", password);
    }

    // Do not mask system Java with an empty JAVA_HOME during development.
    if !jre_path.as_os_str().is_empty() {
        let mut search_paths = vec![jre_path.join("bin")];
        if let Some(current_path) = std::env::var_os("PATH") {
            search_paths.extend(std::env::split_paths(&current_path));
        }
        if let Ok(joined_path) = std::env::join_paths(search_paths) {
            command.env("PATH", joined_path);
        }
        command.env("JAVA_HOME", jre_path);
    }

    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn converter process: {}", e))
}

/// Starts draining the child's stderr on a background thread.
///
/// The child's stderr is piped, so it must be read continuously: if the pipe
/// buffer fills up the child blocks forever. Draining it on a thread also lets
/// the caller surface the converter's error output when a run fails.
///
/// Returns a handle that resolves to the full stderr text once the child closes it.
pub fn capture_stderr(child: &mut Child) -> Option<JoinHandle<String>> {
    child.stderr.take().map(|stderr| {
        std::thread::spawn(move || {
            let mut buffer = String::new();
            let mut reader = BufReader::new(stderr);
            let _ = reader.read_to_string(&mut buffer);
            buffer
        })
    })
}

/// Reads stdout from the child process line-by-line, parses JSON progress messages,
/// and emits Tauri events to the frontend.
///
/// The Python sidecar emits JSON Lines to stdout with the following structure:
/// - `{"type": "progress", "level": "info|warning|error", "message": "..."}`
/// - `{"type": "complete", "output_path": "..."}`
/// - `{"type": "error", "message": "..."}`
///
/// # Arguments
/// * `child` - A mutable reference to the spawned child process.
/// * `app_handle` - A Tauri `AppHandle` used to emit events to the frontend.
///
/// # Returns
/// - `Ok(Some(output_path))` when a "complete" message is received.
/// - `Err(message)` when an "error" message is received.
/// - `Ok(None)` if stdout ends without a complete or error message.
pub fn stream_output(
    child: &mut Child,
    app_handle: &tauri::AppHandle,
) -> Result<Option<String>, String> {
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Failed to capture stdout from converter process".to_string())?;

    let reader = BufReader::new(stdout);

    for line in reader.lines() {
        let line = line.map_err(|e| format!("Failed to read converter output: {}", e))?;

        // Skip empty lines
        if line.trim().is_empty() {
            continue;
        }

        // Parse the JSON line
        let json: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => {
                // Non-JSON output — skip silently
                continue;
            }
        };

        let msg_type = json.get("type").and_then(|v| v.as_str()).unwrap_or("");

        match msg_type {
            "progress" => {
                let level_str = json.get("level").and_then(|v| v.as_str()).unwrap_or("info");
                let message = json
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let level = match level_str {
                    "warning" => LogLevel::Warning,
                    "error" => LogLevel::Error,
                    _ => LogLevel::Info,
                };

                let timestamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;

                let progress = ConversionProgress {
                    timestamp,
                    level,
                    message,
                };

                // Emit progress event to the frontend; ignore errors if no listeners
                let _ = app_handle.emit("conversion-progress", &progress);
            }
            "complete" => {
                let output_path = json
                    .get("output_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                return Ok(Some(output_path));
            }
            "error" => {
                let message = json
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown conversion error")
                    .to_string();
                return Err(message);
            }
            _ => {
                // Unknown message type — skip
                continue;
            }
        }
    }

    Ok(None)
}

/// Maps a sidecar process exit code to a user-facing `ConversionResult`.
///
/// Exit code conventions:
/// - 0: Success
/// - 1: General conversion error
/// - 2: Password required for encrypted PDF
/// - 3: Invalid password
/// - 4: File read error
/// - 5: Output write error
/// - Other: Unexpected error
///
/// # Arguments
/// * `exit_code` - The exit code returned by the Python sidecar process.
/// * `output_path` - The path to the output file/folder (used on success).
///
/// # Returns
/// A `ConversionResult` indicating success or failure with an appropriate error message.
pub fn handle_exit(exit_code: i32, output_path: Option<String>) -> ConversionResult {
    match exit_code {
        0 => match output_path.filter(|path| !path.trim().is_empty()) {
            Some(output_path) => ConversionResult {
                success: true,
                output_path,
                error: None,
            },
            None => ConversionResult {
                success: false,
                output_path: String::new(),
                error: Some(
                    "Converter exited successfully but did not report an output path".to_string(),
                ),
            },
        },
        1 => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some("Conversion failed: general error".to_string()),
        },
        2 => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some("This PDF is password-protected. Please provide a password.".to_string()),
        },
        3 => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some("Invalid password for this PDF".to_string()),
        },
        4 => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some("File read error: unable to access the input file".to_string()),
        },
        5 => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some("Output write error: unable to write to the output directory".to_string()),
        },
        other => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some(format!(
                "Conversion failed with unexpected error (code: {})",
                other
            )),
        },
    }
}

/// Combines the JSON Lines protocol outcome with the process's actual exit status.
pub fn finalize_conversion_result(
    stream_result: Result<Option<String>, String>,
    exit_code: i32,
    stderr_text: &str,
) -> ConversionResult {
    let mut result = match stream_result {
        Ok(Some(output_path)) if exit_code == 0 && !output_path.trim().is_empty() => {
            handle_exit(0, Some(output_path))
        }
        Ok(_) if exit_code == 0 => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some(
                "Converter exited successfully but did not report an output path".to_string(),
            ),
        },
        Ok(_) => handle_exit(exit_code, None),
        Err(message) => ConversionResult {
            success: false,
            output_path: String::new(),
            error: Some(message),
        },
    };

    if !result.success && !stderr_text.trim().is_empty() {
        let detail = stderr_text.trim();
        result.error = Some(match result.error {
            Some(existing) => format!("{} Details: {}", existing, detail),
            None => detail.to_string(),
        });
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_handle_exit_success_with_output_path() {
        let result = handle_exit(0, Some("/output/document.md".to_string()));
        assert!(result.success);
        assert_eq!(result.output_path, "/output/document.md");
        assert!(result.error.is_none());
    }

    #[test]
    fn test_handle_exit_success_without_output_path() {
        let result = handle_exit(0, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(
            result.error.unwrap(),
            "Converter exited successfully but did not report an output path"
        );
    }

    #[test]
    fn test_handle_exit_general_error() {
        let result = handle_exit(1, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(result.error.unwrap(), "Conversion failed: general error");
    }

    #[test]
    fn test_handle_exit_password_required() {
        let result = handle_exit(2, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(
            result.error.unwrap(),
            "This PDF is password-protected. Please provide a password."
        );
    }

    #[test]
    fn test_handle_exit_invalid_password() {
        let result = handle_exit(3, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(result.error.unwrap(), "Invalid password for this PDF");
    }

    #[test]
    fn test_handle_exit_file_read_error() {
        let result = handle_exit(4, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(
            result.error.unwrap(),
            "File read error: unable to access the input file"
        );
    }

    #[test]
    fn test_handle_exit_output_write_error() {
        let result = handle_exit(5, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(
            result.error.unwrap(),
            "Output write error: unable to write to the output directory"
        );
    }

    #[test]
    fn test_handle_exit_unexpected_error_code() {
        let result = handle_exit(42, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(
            result.error.unwrap(),
            "Conversion failed with unexpected error (code: 42)"
        );
    }

    #[test]
    fn test_handle_exit_negative_error_code() {
        let result = handle_exit(-1, None);
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert_eq!(
            result.error.unwrap(),
            "Conversion failed with unexpected error (code: -1)"
        );
    }

    #[test]
    fn test_handle_exit_non_zero_ignores_output_path() {
        let result = handle_exit(1, Some("/output/document.md".to_string()));
        assert!(!result.success);
        assert_eq!(result.output_path, "");
        assert!(result.error.is_some());
    }

    fn sample_params() -> ConversionParams {
        ConversionParams {
            file_path: r"C:\docs\input.pdf".to_string(),
            page_range: Some("1-3".to_string()),
            password: Some("top secret".to_string()),
            image_format: ImageFormat::Png,
            reading_order: ReadingOrder::Off,
            ocr_mode: OcrMode::Always,
            overwrite: false,
        }
    }

    #[test]
    fn test_build_converter_args_keeps_password_out_of_command_line() {
        let args = build_converter_args(
            &sample_params(),
            Path::new(r"C:\docs\converted"),
            Path::new(r"C:\cache\ocr"),
        );
        assert!(!args.iter().any(|value| value == "--password"));
        assert!(!args.iter().any(|value| value == "top secret"));
        assert!(!args.iter().any(|value| value == "--format"));
        assert!(args.iter().any(|value| value == "1-3"));
        assert!(args.iter().any(|value| value == "--reading-order"));
        assert!(args.iter().any(|value| value == "off"));
        assert!(args.iter().any(|value| value == "--ocr-mode"));
        assert!(args.iter().any(|value| value == "always"));
        assert!(args.iter().any(|value| value == r"C:\cache\ocr"));
    }

    #[test]
    fn test_finalize_result_rejects_nonzero_exit_after_complete_message() {
        let result =
            finalize_conversion_result(Ok(Some(r"C:\docs\converted".to_string())), 5, "disk full");
        assert!(!result.success);
        assert!(result.error.unwrap().contains("disk full"));
    }

    #[test]
    fn test_finalize_result_requires_output_path() {
        let result = finalize_conversion_result(Ok(None), 0, "");
        assert!(!result.success);
        assert!(result
            .error
            .unwrap()
            .contains("did not report an output path"));
    }

    #[test]
    fn test_finalize_result_preserves_protocol_error_and_stderr() {
        let result = finalize_conversion_result(
            Err("Invalid password".to_string()),
            3,
            "converter diagnostic",
        );
        assert_eq!(
            result.error.unwrap(),
            "Invalid password Details: converter diagnostic"
        );
    }
}
