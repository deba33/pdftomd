use serde::{Deserialize, Serialize};

/// Information about a loaded PDF file.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub size_formatted: String,
    pub page_count: u32,
    pub path: String,
}

/// Parameters for a conversion operation.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConversionParams {
    pub file_path: String,
    pub output_format: OutputFormat,
    pub page_range: Option<String>,
    pub password: Option<String>,
    pub image_format: ImageFormat,
    pub image_quality: u8,
    pub output_folder_name: String,
}

/// The target output format for conversion.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum OutputFormat {
    Markdown,
    Html,
    Hybrid,
}

/// The image format for extracted images.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
}

/// Result of a conversion operation.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConversionResult {
    pub success: bool,
    pub output_path: String,
    pub error: Option<String>,
}

/// A progress message emitted during conversion.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionProgress {
    pub timestamp: u64,
    pub level: LogLevel,
    pub message: String,
}

/// Severity level for console log messages.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

/// Result of a validation operation for real-time frontend validation.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ValidationResult {
    pub valid: bool,
    pub error: Option<String>,
}
