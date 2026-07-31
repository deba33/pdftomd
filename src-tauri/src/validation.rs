use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Validates that a file begins with the PDF header signature "%PDF-".
///
/// Reads the first 5 bytes of the file and checks if they match the ASCII
/// encoding of "%PDF-".
///
/// # Returns
/// - `Ok(true)` if the file starts with "%PDF-"
/// - `Ok(false)` if the file is shorter than 5 bytes or doesn't start with "%PDF-"
/// - `Err(String)` if the file cannot be opened or read
pub fn validate_pdf_header(path: &Path) -> Result<bool, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;

    let mut buffer = [0u8; 5];
    let bytes_read = file
        .read(&mut buffer)
        .map_err(|e| format!("Failed to read file: {}", e))?;

    if bytes_read < 5 {
        return Ok(false);
    }

    Ok(&buffer == b"%PDF-")
}



/// Formats a byte count into a human-readable string.
///
/// - Values under 1024: "{n} bytes" (no decimal places)
/// - Values from 1024 to 1,048,575: "{n.xx} KB" (two decimal places)
/// - Values 1,048,576 and above: "{n.xx} MB" (two decimal places)
pub fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} bytes", bytes)
    } else if bytes < 1_048_576 {
        format!("{:.2} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / 1_048_576.0)
    }
}

/// Parses a page range string into a sorted, deduplicated vector of page numbers.
///
/// Accepts:
/// - Empty/whitespace-only input: returns Ok(empty vec) meaning "all pages" (caller handles)
/// - Comma-separated page numbers: "1, 3, 7"
/// - Hyphenated ranges: "1-5"
/// - Mixed notation: "1, 3, 5-10"
///
/// Returns an error for:
/// - Invalid syntax (non-numeric characters other than commas, hyphens, whitespace)
/// - Reversed ranges (start > end)
/// - Page numbers less than 1 or greater than max_pages
pub fn parse_page_range(input: &str, max_pages: u32) -> Result<Vec<u32>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let mut pages: Vec<u32> = Vec::new();

    for token in trimmed.split(',') {
        let token = token.trim();
        if token.is_empty() {
            return Err(
                "Invalid page range: expected format like '1-5' or '1, 3, 7'".to_string(),
            );
        }

        if token.contains('-') {
            let parts: Vec<&str> = token.splitn(2, '-').collect();
            let start_str = parts[0].trim();
            let end_str = parts[1].trim();

            if start_str.is_empty() || end_str.is_empty() {
                return Err(
                    "Invalid page range: expected format like '1-5' or '1, 3, 7'".to_string(),
                );
            }

            let start: u32 = start_str.parse().map_err(|_| {
                "Invalid page range: expected format like '1-5' or '1, 3, 7'".to_string()
            })?;
            let end: u32 = end_str.parse().map_err(|_| {
                "Invalid page range: expected format like '1-5' or '1, 3, 7'".to_string()
            })?;

            if start > end {
                return Err(format!(
                    "Invalid range: start ({}) must not be greater than end ({})",
                    start, end
                ));
            }

            if start < 1 || end > max_pages {
                return Err(format!("Pages must be between 1 and {}", max_pages));
            }

            for page in start..=end {
                pages.push(page);
            }
        } else {
            let page: u32 = token.parse().map_err(|_| {
                "Invalid page range: expected format like '1-5' or '1, 3, 7'".to_string()
            })?;

            if page < 1 || page > max_pages {
                return Err(format!("Pages must be between 1 and {}", max_pages));
            }

            pages.push(page);
        }
    }

    pages.sort();
    pages.dedup();
    Ok(pages)
}

/// Characters that are invalid in Windows folder names.
const INVALID_FOLDER_CHARS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Validates a Windows folder name for invalid characters.
///
/// Checks for the following invalid characters: < > : " / \ | ? *
/// Also enforces a maximum length of 200 characters and rejects empty names.
///
/// # Returns
/// - `Ok(())` if the name is valid
/// - `Err(String)` describing the validation failure
pub fn validate_folder_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Folder name cannot be empty".to_string());
    }

    if name.len() > 200 {
        return Err("Folder name must be 200 characters or less".to_string());
    }

    let found_invalid: Vec<char> = INVALID_FOLDER_CHARS
        .iter()
        .filter(|c| name.contains(**c))
        .copied()
        .collect();

    if !found_invalid.is_empty() {
        let chars_display: Vec<String> = found_invalid.iter().map(|c| c.to_string()).collect();
        return Err(format!(
            "Folder name contains invalid characters: {}",
            chars_display.join(", ")
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn create_temp_file(content: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir();
        let id = TEST_FILE_COUNTER.fetch_add(1, Ordering::SeqCst);
        let file_path = dir.join(format!(
            "test_pdf_header_{}_{}.bin",
            std::process::id(),
            id
        ));
        let mut file = fs::File::create(&file_path).unwrap();
        file.write_all(content).unwrap();
        file_path
    }

    #[test]
    fn test_valid_pdf_header() {
        let path = create_temp_file(b"%PDF-1.7 some content here");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_invalid_pdf_header() {
        let path = create_temp_file(b"Hello World, this is not a PDF");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), false);
    }

    #[test]
    fn test_file_too_short() {
        let path = create_temp_file(b"%PD");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), false);
    }

    #[test]
    fn test_empty_file() {
        let path = create_temp_file(b"");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), false);
    }

    #[test]
    fn test_exactly_5_bytes_valid() {
        let path = create_temp_file(b"%PDF-");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_exactly_5_bytes_invalid() {
        let path = create_temp_file(b"ABCDE");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), false);
    }

    #[test]
    fn test_nonexistent_file() {
        let path = Path::new("/nonexistent/path/to/file.pdf");
        let result = validate_pdf_header(path);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Failed to open file"));
    }

    #[test]
    fn test_4_bytes_file() {
        let path = create_temp_file(b"%PDF");
        let result = validate_pdf_header(&path);
        fs::remove_file(&path).ok();
        assert_eq!(result.unwrap(), false);
    }

    // --- parse_page_range tests ---

    #[test]
    fn test_parse_page_range_empty_input() {
        let result = parse_page_range("", 10);
        assert_eq!(result.unwrap(), Vec::<u32>::new());
    }

    #[test]
    fn test_parse_page_range_whitespace_only() {
        let result = parse_page_range("   ", 10);
        assert_eq!(result.unwrap(), Vec::<u32>::new());
    }

    #[test]
    fn test_parse_page_range_single_page() {
        let result = parse_page_range("5", 10);
        assert_eq!(result.unwrap(), vec![5]);
    }

    #[test]
    fn test_parse_page_range_single_range() {
        let result = parse_page_range("3-7", 10);
        assert_eq!(result.unwrap(), vec![3, 4, 5, 6, 7]);
    }

    #[test]
    fn test_parse_page_range_comma_separated() {
        let result = parse_page_range("1, 3, 7", 10);
        assert_eq!(result.unwrap(), vec![1, 3, 7]);
    }

    #[test]
    fn test_parse_page_range_mixed_notation() {
        let result = parse_page_range("1, 3, 5-10", 10);
        assert_eq!(result.unwrap(), vec![1, 3, 5, 6, 7, 8, 9, 10]);
    }

    #[test]
    fn test_parse_page_range_overlapping_ranges() {
        let result = parse_page_range("1-5, 3-7", 10);
        assert_eq!(result.unwrap(), vec![1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn test_parse_page_range_duplicates_removed() {
        let result = parse_page_range("3, 3, 5, 5", 10);
        assert_eq!(result.unwrap(), vec![3, 5]);
    }

    #[test]
    fn test_parse_page_range_unsorted_input_sorted_output() {
        let result = parse_page_range("7, 2, 5", 10);
        assert_eq!(result.unwrap(), vec![2, 5, 7]);
    }

    #[test]
    fn test_parse_page_range_whitespace_handling() {
        let result = parse_page_range("  1 , 3 , 5 - 7  ", 10);
        assert_eq!(result.unwrap(), vec![1, 3, 5, 6, 7]);
    }

    #[test]
    fn test_parse_page_range_single_page_range() {
        // Range where start == end
        let result = parse_page_range("5-5", 10);
        assert_eq!(result.unwrap(), vec![5]);
    }

    #[test]
    fn test_parse_page_range_reversed_range_error() {
        let result = parse_page_range("7-3", 10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Invalid range: start (7) must not be greater than end (3)"
        );
    }

    #[test]
    fn test_parse_page_range_page_zero_error() {
        let result = parse_page_range("0", 10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Pages must be between 1 and 10");
    }

    #[test]
    fn test_parse_page_range_page_exceeds_max_error() {
        let result = parse_page_range("11", 10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Pages must be between 1 and 10");
    }

    #[test]
    fn test_parse_page_range_range_exceeds_max_error() {
        let result = parse_page_range("8-12", 10);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Pages must be between 1 and 10");
    }

    #[test]
    fn test_parse_page_range_invalid_syntax_letters() {
        let result = parse_page_range("abc", 10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Invalid page range: expected format like '1-5' or '1, 3, 7'"
        );
    }

    #[test]
    fn test_parse_page_range_invalid_syntax_special_chars() {
        let result = parse_page_range("1; 2", 10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Invalid page range: expected format like '1-5' or '1, 3, 7'"
        );
    }

    #[test]
    fn test_parse_page_range_trailing_comma() {
        let result = parse_page_range("1, 2,", 10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Invalid page range: expected format like '1-5' or '1, 3, 7'"
        );
    }

    #[test]
    fn test_parse_page_range_dangling_hyphen() {
        let result = parse_page_range("5-", 10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Invalid page range: expected format like '1-5' or '1, 3, 7'"
        );
    }

    #[test]
    fn test_parse_page_range_leading_hyphen() {
        let result = parse_page_range("-5", 10);
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err(),
            "Invalid page range: expected format like '1-5' or '1, 3, 7'"
        );
    }

    #[test]
    fn test_parse_page_range_max_boundary() {
        let result = parse_page_range("10", 10);
        assert_eq!(result.unwrap(), vec![10]);
    }

    #[test]
    fn test_parse_page_range_first_page() {
        let result = parse_page_range("1", 10);
        assert_eq!(result.unwrap(), vec![1]);
    }

    // --- format_file_size tests ---

    #[test]
    fn test_format_file_size_zero_bytes() {
        assert_eq!(format_file_size(0), "0 bytes");
    }

    #[test]
    fn test_format_file_size_below_kb() {
        assert_eq!(format_file_size(1023), "1023 bytes");
    }

    #[test]
    fn test_format_file_size_exact_kb() {
        assert_eq!(format_file_size(1024), "1.00 KB");
    }

    #[test]
    fn test_format_file_size_upper_kb_boundary() {
        assert_eq!(format_file_size(1_048_575), "1024.00 KB");
    }

    #[test]
    fn test_format_file_size_exact_mb() {
        assert_eq!(format_file_size(1_048_576), "1.00 MB");
    }

    #[test]
    fn test_format_file_size_large_mb() {
        assert_eq!(format_file_size(10_485_760), "10.00 MB");
    }

    // --- validate_folder_name tests ---

    #[test]
    fn test_validate_folder_name_valid() {
        assert_eq!(validate_folder_name("my-document"), Ok(()));
    }

    #[test]
    fn test_validate_folder_name_valid_with_spaces() {
        assert_eq!(validate_folder_name("My Document 2024"), Ok(()));
    }

    #[test]
    fn test_validate_folder_name_empty() {
        assert_eq!(
            validate_folder_name(""),
            Err("Folder name cannot be empty".to_string())
        );
    }

    #[test]
    fn test_validate_folder_name_max_length() {
        let name = "a".repeat(200);
        assert_eq!(validate_folder_name(&name), Ok(()));
    }

    #[test]
    fn test_validate_folder_name_over_max_length() {
        let name = "a".repeat(201);
        assert_eq!(
            validate_folder_name(&name),
            Err("Folder name must be 200 characters or less".to_string())
        );
    }

    #[test]
    fn test_validate_folder_name_invalid_less_than() {
        let result = validate_folder_name("test<name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("<"));
    }

    #[test]
    fn test_validate_folder_name_invalid_greater_than() {
        let result = validate_folder_name("test>name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains(">"));
    }

    #[test]
    fn test_validate_folder_name_invalid_colon() {
        let result = validate_folder_name("test:name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains(":"));
    }

    #[test]
    fn test_validate_folder_name_invalid_double_quote() {
        let result = validate_folder_name("test\"name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("\""));
    }

    #[test]
    fn test_validate_folder_name_invalid_forward_slash() {
        let result = validate_folder_name("test/name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("/"));
    }

    #[test]
    fn test_validate_folder_name_invalid_backslash() {
        let result = validate_folder_name("test\\name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("\\"));
    }

    #[test]
    fn test_validate_folder_name_invalid_pipe() {
        let result = validate_folder_name("test|name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("|"));
    }

    #[test]
    fn test_validate_folder_name_invalid_question_mark() {
        let result = validate_folder_name("test?name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("?"));
    }

    #[test]
    fn test_validate_folder_name_invalid_asterisk() {
        let result = validate_folder_name("test*name");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("*"));
    }

    #[test]
    fn test_validate_folder_name_multiple_invalid_chars() {
        let result = validate_folder_name("test<name>with:chars");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("<"));
        assert!(err.contains(">"));
        assert!(err.contains(":"));
    }
}
