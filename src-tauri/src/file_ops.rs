use std::fs::File;
use std::path::{Path, PathBuf};

/// Returns the Markdown file written beside the input PDF.
pub fn markdown_output_path(file_path: &Path) -> Result<PathBuf, String> {
    if file_path.file_name().is_none() {
        return Err("Cannot determine the input file name".to_string());
    }

    file_path
        .parent()
        .ok_or_else(|| "Cannot determine parent directory of input file".to_string())?;

    Ok(file_path.with_extension("md"))
}

/// Verify that a file exists, is not a directory, and can be opened for reading.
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
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_markdown_output_path_is_beside_pdf() {
        let path = Path::new(r"C:\Users\docs\document.pdf");
        assert_eq!(
            markdown_output_path(path).unwrap(),
            PathBuf::from(r"C:\Users\docs\document.md")
        );
    }

    #[test]
    fn test_markdown_output_path_handles_multiple_dots() {
        let path = Path::new(r"C:\Users\docs\report.final.PDF");
        assert_eq!(
            markdown_output_path(path).unwrap(),
            PathBuf::from(r"C:\Users\docs\report.final.md")
        );
    }

    #[test]
    fn test_markdown_output_path_rejects_empty_path() {
        assert!(markdown_output_path(Path::new("")).is_err());
    }

    #[test]
    fn test_check_file_accessible_valid_file() {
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
        assert_eq!(result.unwrap_err(), "File does not exist");
    }

    #[test]
    fn test_check_file_accessible_path_is_directory() {
        let dir = TempDir::new().unwrap();
        let result = check_file_accessible(dir.path());
        assert_eq!(result.unwrap_err(), "Path is not a file");
    }
}
