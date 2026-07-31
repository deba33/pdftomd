use std::fs::File;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::OutputFormat;

/// Derives the default output folder name from a PDF file path.
/// Extracts the file stem (filename without the .pdf extension).
/// Returns "output" as a fallback if no stem can be determined.
pub fn derive_output_folder_name(file_path: &Path) -> String {
    file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string()
}

/// Derives the output filename(s) from a base name and output format.
/// Returns a Vec of filenames with appropriate extensions:
/// - Markdown → vec!["base_name.md"]
/// - Html → vec!["base_name.html"]
/// - Hybrid → vec!["base_name.md", "base_name.html"]
pub fn derive_output_filename(base_name: &str, format: &OutputFormat) -> Vec<String> {
    match format {
        OutputFormat::Markdown => vec![format!("{}.md", base_name)],
        OutputFormat::Html => vec![format!("{}.html", base_name)],
        OutputFormat::Hybrid => vec![
            format!("{}.md", base_name),
            format!("{}.html", base_name),
        ],
    }
}

/// Creates the output folder structure for a PDF conversion.
///
/// Creates `base_path/folder_name/` and `base_path/folder_name/image/` directories.
///
/// # Arguments
/// * `base_path` - The parent directory (same directory as the source PDF)
/// * `folder_name` - The output folder name (default: PDF filename without extension)
///
/// # Returns
/// * `Ok(PathBuf)` - The path to the created output folder
/// * `Err(String)` - A descriptive error message if folder creation fails
pub fn create_output_structure(base_path: &Path, folder_name: &str) -> Result<PathBuf, String> {
    let output_folder = base_path.join(folder_name);
    let image_folder = output_folder.join("image");

    fs::create_dir_all(&output_folder).map_err(|e| {
        format!(
            "Failed to create output folder '{}': {}",
            output_folder.display(),
            e
        )
    })?;

    fs::create_dir_all(&image_folder).map_err(|e| {
        format!(
            "Failed to create image folder '{}': {}",
            image_folder.display(),
            e
        )
    })?;

    Ok(output_folder)
}

/// Check if a folder already exists at the given path.
///
/// Returns `true` if the path exists and is a directory, `false` otherwise.
pub fn check_folder_exists(path: &Path) -> bool {
    path.is_dir()
}

/// Verify that a file exists, is not locked, and is readable.
///
/// Returns `Ok(())` if the file is accessible, or an error message describing
/// the issue (file does not exist, path is not a file, or file is inaccessible).
pub fn check_file_accessible(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("File does not exist".to_string());
    }

    if !path.is_file() {
        return Err("Path is not a file".to_string());
    }

    File::open(path).map_err(|e| format!("File is inaccessible: {}", e))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use tempfile::TempDir;

    #[test]
    fn test_derive_output_folder_name_standard_pdf() {
        let path = Path::new("C:\\Users\\docs\\document.pdf");
        assert_eq!(derive_output_folder_name(path), "document");
    }

    #[test]
    fn test_derive_output_folder_name_with_spaces() {
        let path = Path::new("C:\\Users\\docs\\My File.pdf");
        assert_eq!(derive_output_folder_name(path), "My File");
    }

    #[test]
    fn test_derive_output_folder_name_no_extension() {
        let path = Path::new("C:\\Users\\docs\\file");
        assert_eq!(derive_output_folder_name(path), "file");
    }

    #[test]
    fn test_derive_output_folder_name_empty_path() {
        let path = Path::new("");
        assert_eq!(derive_output_folder_name(path), "output");
    }

    #[test]
    fn test_derive_output_folder_name_just_filename() {
        let path = Path::new("report.pdf");
        assert_eq!(derive_output_folder_name(path), "report");
    }

    #[test]
    fn test_derive_output_folder_name_multiple_dots() {
        let path = Path::new("my.report.v2.pdf");
        assert_eq!(derive_output_folder_name(path), "my.report.v2");
    }

    #[test]
    fn test_derive_output_filename_markdown() {
        let result = derive_output_filename("document", &OutputFormat::Markdown);
        assert_eq!(result, vec!["document.md"]);
    }

    #[test]
    fn test_derive_output_filename_html() {
        let result = derive_output_filename("document", &OutputFormat::Html);
        assert_eq!(result, vec!["document.html"]);
    }

    #[test]
    fn test_derive_output_filename_hybrid() {
        let result = derive_output_filename("document", &OutputFormat::Hybrid);
        assert_eq!(result, vec!["document.md", "document.html"]);
    }

    #[test]
    fn test_derive_output_filename_with_spaces() {
        let result = derive_output_filename("My Report", &OutputFormat::Markdown);
        assert_eq!(result, vec!["My Report.md"]);
    }

    #[test]
    fn test_derive_output_filename_hybrid_produces_two_files() {
        let result = derive_output_filename("test", &OutputFormat::Hybrid);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&"test.md".to_string()));
        assert!(result.contains(&"test.html".to_string()));
    }

    // create_output_structure tests

    #[test]
    fn test_create_output_structure_creates_folders() {
        let temp_dir = TempDir::new().unwrap();
        let base_path = temp_dir.path();

        let result = create_output_structure(base_path, "my_document");

        assert!(result.is_ok());
        let output_folder = result.unwrap();
        assert_eq!(output_folder, base_path.join("my_document"));
        assert!(output_folder.exists());
        assert!(output_folder.is_dir());
        assert!(output_folder.join("image").exists());
        assert!(output_folder.join("image").is_dir());
    }

    #[test]
    fn test_create_output_structure_returns_correct_path() {
        let temp_dir = TempDir::new().unwrap();
        let base_path = temp_dir.path();

        let result = create_output_structure(base_path, "test_pdf");

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), base_path.join("test_pdf"));
    }

    #[test]
    fn test_create_output_structure_with_spaces_in_name() {
        let temp_dir = TempDir::new().unwrap();
        let base_path = temp_dir.path();

        let result = create_output_structure(base_path, "my document name");

        assert!(result.is_ok());
        let output_folder = result.unwrap();
        assert!(output_folder.exists());
        assert!(output_folder.join("image").exists());
    }

    #[test]
    fn test_create_output_structure_idempotent() {
        let temp_dir = TempDir::new().unwrap();
        let base_path = temp_dir.path();

        // Call twice — should succeed both times since create_dir_all is idempotent
        let result1 = create_output_structure(base_path, "doc");
        let result2 = create_output_structure(base_path, "doc");

        assert!(result1.is_ok());
        assert!(result2.is_ok());
        assert_eq!(result1.unwrap(), result2.unwrap());
    }

    #[test]
    fn test_create_output_structure_invalid_base_path() {
        // Use a path that doesn't exist and can't be created
        let invalid_base = Path::new("Z:\\nonexistent\\path\\that\\should\\not\\exist");

        let result = create_output_structure(invalid_base, "output");

        assert!(result.is_err());
        let err_msg = result.unwrap_err();
        assert!(err_msg.contains("Failed to create output folder"));
    }

    #[test]
    fn test_create_output_structure_nested_base_path() {
        let temp_dir = TempDir::new().unwrap();
        let nested_base = temp_dir.path().join("level1").join("level2");
        fs::create_dir_all(&nested_base).unwrap();

        let result = create_output_structure(&nested_base, "output");

        assert!(result.is_ok());
        let output_folder = result.unwrap();
        assert!(output_folder.exists());
        assert!(output_folder.join("image").exists());
    }

    // check_folder_exists tests

    #[test]
    fn test_check_folder_exists_existing_folder() {
        let dir = TempDir::new().unwrap();
        assert!(check_folder_exists(dir.path()));
    }

    #[test]
    fn test_check_folder_exists_non_existing_folder() {
        let dir = TempDir::new().unwrap();
        let non_existing = dir.path().join("does_not_exist");
        assert!(!check_folder_exists(&non_existing));
    }

    #[test]
    fn test_check_folder_exists_file_not_folder() {
        let dir = TempDir::new().unwrap();
        let file_path = dir.path().join("test.txt");
        File::create(&file_path).unwrap();
        assert!(!check_folder_exists(&file_path));
    }

    // check_file_accessible tests

    #[test]
    fn test_check_file_accessible_valid_file() {
        use std::io::Write;
        let dir = TempDir::new().unwrap();
        let file_path = dir.path().join("test.pdf");
        let mut file = File::create(&file_path).unwrap();
        file.write_all(b"hello").unwrap();
        drop(file);

        assert!(check_file_accessible(&file_path).is_ok());
    }

    #[test]
    fn test_check_file_accessible_non_existing_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nonexistent.pdf");
        let result = check_file_accessible(&path);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "File does not exist");
    }

    #[test]
    fn test_check_file_accessible_path_is_directory() {
        let dir = TempDir::new().unwrap();
        let result = check_file_accessible(dir.path());
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Path is not a file");
    }
}
