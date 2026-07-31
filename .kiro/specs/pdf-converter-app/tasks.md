# Implementation Plan: PDF Converter App

## Overview

This plan implements a Tauri 2.0 desktop application that converts PDF files to Markdown, HTML, or hybrid format using opendataloader-pdf. The implementation follows a bottom-up approach: Rust validation and file operations first, then sidecar integration, then the React frontend, and finally wiring everything together.

## Tasks

- [x] 1. Set up project structure and core types
  - [x] 1.1 Initialize Tauri 2.0 project with React + TypeScript frontend
    - Create Tauri project structure with `src-tauri/` for Rust backend and `src/` for React frontend
    - Configure `Cargo.toml` with dependencies: serde, serde_json, tauri, tokio
    - Configure `package.json` with dependencies: react, typescript, fast-check (dev)
    - Set up TypeScript strict mode and path aliases
    - _Requirements: 10.1, 10.2_

  - [x] 1.2 Define Rust data structures and enums
    - Create `src-tauri/src/models.rs` with `FileInfo`, `ConversionParams`, `ConversionResult`, `ConversionProgress`, `OutputFormat`, `ImageFormat`, `LogLevel` structs/enums
    - Derive `Serialize`, `Deserialize`, `Debug`, `Clone` as appropriate
    - _Requirements: 2.1, 6.1, 7.1_

  - [x] 1.3 Define TypeScript interfaces and state types
    - Create `src/types.ts` with `AppState`, `FileInfo`, `ConversionParams`, `ConversionResult`, `ConsoleMessage`, `ValidationResult` interfaces
    - Define union types for output format, image format, and image quality
    - _Requirements: 2.1, 6.1, 7.1_

- [x] 2. Implement Rust validation module
  - [x] 2.1 Implement `format_file_size` in `validation.rs`
    - Create `src-tauri/src/validation.rs`
    - Implement formatting: bytes (<1024), KB (1024–1048575), MB (≥1048576) with two decimal places
    - _Requirements: 1.2_

  - [x]\* 2.2 Write property test for file size formatting
    - **Property 1: File size formatting correctness**
    - Use proptest with arbitrary `u64` values to verify formatting boundaries and rounding
    - **Validates: Requirements 1.2**

  - [x] 2.3 Implement `validate_pdf_header` in `validation.rs`
    - Read first 5 bytes of file, check for `%PDF-` ASCII signature
    - Return `Result<bool, String>` with appropriate error for short files or read failures
    - _Requirements: 1.4_

  - [x]\* 2.4 Write property test for PDF header validation
    - **Property 2: PDF header validation**
    - Use proptest with random byte arrays (5+ bytes), verify returns true iff first 5 bytes equal `%PDF-`
    - **Validates: Requirements 1.4**

  - [x] 2.5 Implement `parse_page_range` in `validation.rs`
    - Parse comma-separated values and hyphenated ranges (e.g., "1, 3, 5-10")
    - Return sorted, deduplicated `Vec<u32>` of page numbers
    - Validate: no reversed ranges, all pages in 1..=max_pages, valid syntax
    - Return descriptive error messages for invalid input
    - _Requirements: 3.2, 3.3, 3.4, 3.5, 3.6, 3.7_

  - [x]\* 2.6 Write property test for page range parsing round-trip
    - **Property 3: Page range parsing round-trip**
    - Generate random valid page numbers/ranges within bounds, verify output is sorted and deduplicated
    - **Validates: Requirements 3.2, 3.3, 3.4**

  - [x]\* 2.7 Write property test for invalid page range rejection
    - **Property 4: Invalid page range rejection**
    - Generate strings with invalid characters, reversed ranges, out-of-bound numbers; verify error is returned
    - **Validates: Requirements 3.6, 3.7**

  - [x] 2.8 Implement `validate_folder_name` in `validation.rs`
    - Check for Windows-invalid path characters: `< > : " / \ | ? *`
    - Enforce 200-character maximum length
    - Return error listing disallowed characters found
    - _Requirements: 8.3_

  - [x]\* 2.9 Write property test for invalid folder name character detection
    - **Property 7: Invalid folder name character detection**
    - Generate strings with/without invalid Windows path characters, verify correct acceptance/rejection
    - **Validates: Requirements 8.3**

- [x] 3. Checkpoint - Ensure validation tests pass
  - Ensure all tests pass, ask the user if questions arise.

- [x] 4. Implement Rust file operations module
  - [x] 4.1 Implement `create_output_structure` in `file_ops.rs`
    - Create `src-tauri/src/file_ops.rs`
    - Create output folder and nested "image" subfolder
    - Return the created output folder path
    - _Requirements: 8.1, 8.4_

  - [x] 4.2 Implement `check_folder_exists` and `check_file_accessible` in `file_ops.rs`
    - `check_folder_exists`: Return bool indicating if output folder already exists
    - `check_file_accessible`: Verify file exists, is not locked, and is readable
    - _Requirements: 1.3, 1.5, 8.7_

  - [x] 4.3 Implement `derive_output_folder_name` and `derive_output_filename` in `file_ops.rs`
    - `derive_output_folder_name`: Extract base name (without .pdf extension) from file path
    - `derive_output_filename`: Concatenate base name with format extension (.md, .html, or both)
    - _Requirements: 8.1, 8.6_

  - [x]\* 4.4 Write property test for output folder name derivation
    - **Property 6: Output folder name derivation**
    - Generate random valid Windows filenames with .pdf extension, verify derived name equals filename without extension
    - **Validates: Requirements 8.1**

  - [x]\* 4.5 Write property test for output filename derivation
    - **Property 8: Output filename derivation**
    - Generate random filenames × 3 output formats, verify correct extension mapping
    - **Validates: Requirements 8.6**

- [x] 5. Implement Python sidecar script
  - [x] 5.1 Create `converter.py` sidecar script
    - Create `src-tauri/sidecar/converter.py`
    - Implement CLI argument parsing: `--input`, `--output-dir`, `--format`, `--pages`, `--password`, `--image-format`, `--image-quality`
    - Invoke `opendataloader_pdf.convert()` with parsed parameters
    - Print JSON Lines progress messages to stdout
    - Use exit codes: 0 (success), 1 (general error), 2 (password required), 3 (invalid password), 4 (read error), 5 (write error)
    - _Requirements: 4.2, 4.5, 9.5_

  - [x] 5.2 Implement structured progress output in `converter.py`
    - Emit JSON lines with `type` field: "progress", "complete", "error"
    - Include `level` (info/warning/error) and `message` fields
    - Log image extraction failures as warnings and continue processing
    - _Requirements: 5.3, 6.4, 9.4_

- [x] 6. Implement Rust sidecar process management
  - [x] 6.1 Implement `spawn_converter` in `sidecar.rs`
    - Create `src-tauri/src/sidecar.rs`
    - Spawn Python process with CLI arguments constructed from `ConversionParams`
    - Configure stdin/stdout/stderr pipes
    - _Requirements: 9.5_

  - [x] 6.2 Implement `stream_output` in `sidecar.rs`
    - Read stdout line-by-line from the child process
    - Parse JSON lines into `ConversionProgress` structs
    - Emit Tauri events (`conversion-progress`) to frontend
    - _Requirements: 5.3_

  - [x] 6.3 Implement `handle_exit` in `sidecar.rs`
    - Map exit codes to user-facing error messages
    - Return `ConversionResult` with success/failure and error details
    - _Requirements: 4.3, 4.5, 9.4_

- [x] 7. Implement Rust IPC command handlers
  - [x] 7.1 Implement `select_pdf_file` command in `commands.rs`
    - Create `src-tauri/src/commands.rs`
    - Open native file dialog filtered to `.pdf` files
    - Validate PDF header using `validation::validate_pdf_header`
    - Check file accessibility using `file_ops::check_file_accessible`
    - Return `FileInfo` with name, size, formatted size, page count, and path
    - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5_

  - [x] 7.2 Implement `start_conversion` command in `commands.rs`
    - Validate all parameters using validation module
    - Check/create output folder structure
    - Handle overwrite confirmation flow
    - Spawn Python sidecar and stream output
    - Return `ConversionResult`
    - _Requirements: 9.1, 9.2, 9.5_

  - [x] 7.3 Implement `validate_page_range` and `validate_output_folder` commands in `commands.rs`
    - Expose validation functions as Tauri commands for real-time frontend validation
    - Return `ValidationResult` with valid/error fields
    - _Requirements: 3.6, 3.7, 8.3_

  - [x] 7.4 Wire up commands in `main.rs`
    - Register all IPC commands with Tauri app builder
    - Configure sidecar resource paths
    - Set up event system for progress streaming
    - _Requirements: 9.5_

- [x] 8. Checkpoint - Ensure Rust backend compiles and unit tests pass
  - Ensure all tests pass, ask the user if questions arise.

- [x] 9. Implement React frontend components
  - [x] 9.1 Implement `FileSelector` component
    - Create `src/components/FileSelector.tsx`
    - Render "Select PDF" button that invokes `select_pdf_file` command
    - Display file name and formatted size when a file is selected
    - Show error messages for invalid/inaccessible files
    - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5_

  - [x] 9.2 Implement `ConversionSettings` component
    - Create `src/components/ConversionSettings.tsx`
    - Output format radio group (Markdown default, HTML, Hybrid)
    - Page range text input with real-time validation via `validate_page_range` command
    - Password input field (masked, 128 char max)
    - Image format radio group (PNG default, JPEG, WebP)
    - Image quality radio group (50%, 75%, 90% default, 100%) — disabled when PNG is selected
    - Output folder name text input (200 char max) with validation via `validate_output_folder` command
    - _Requirements: 2.1, 2.2, 2.3, 3.1, 3.6, 4.1, 6.1, 6.2, 7.1, 7.2, 7.4, 8.2, 8.3_

  - [x] 9.3 Implement `ConvertButton` component
    - Create `src/components/ConvertButton.tsx`
    - Enable only when: file is loaded, no page range error, no folder name error
    - Show spinner/progress indicator during conversion
    - Invoke `start_conversion` command on click
    - Disable during conversion, re-enable on completion
    - _Requirements: 9.1, 9.2, 9.6_

  - [x] 9.4 Implement `ConsoleLog` component
    - Create `src/components/ConsoleLog.tsx`
    - Toggle control (default: hidden)
    - Listen to `conversion-progress` Tauri events and accumulate messages
    - Scrollable display area with message level styling (info/warning/error)
    - Retain messages when toggled off, display all when toggled back on
    - Clear messages when new conversion starts
    - Cap at 10,000 lines
    - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.5, 5.6_

  - [x]\* 9.5 Write property test for console message retention across toggle
    - **Property 5: Console message retention across toggle**
    - Use fast-check to generate random arrays of ConsoleMessage objects, verify toggling off/on preserves all messages in order
    - **Validates: Requirements 5.4**

  - [x] 9.6 Implement `StatusBar` component
    - Create `src/components/StatusBar.tsx`
    - Display success message with output folder path on conversion success
    - Display error message with details on conversion failure
    - _Requirements: 9.3, 9.4_

  - [x]\* 9.7 Write property test for Convert button enable logic
    - **Property 9: Convert button enable logic**
    - Use fast-check to generate random AppState objects, verify button enabled iff: selectedFile is non-null, pageRangeError is null, folderNameError is null
    - **Validates: Requirements 9.1**

- [x] 10. Wire up App component and state management
  - [x] 10.1 Implement `App` root component with state management
    - Create `src/App.tsx` with global `AppState` using React hooks (useState/useReducer)
    - Set default values: Markdown format, PNG image format, 90% quality, console off
    - Wire child components with state and callbacks
    - Handle overwrite confirmation dialog when output folder exists
    - _Requirements: 2.2, 5.2, 6.2, 7.2, 8.7_

  - [x] 10.2 Implement Tauri event listeners and IPC integration
    - Set up `conversion-progress` event listener to feed ConsoleLog
    - Connect ConvertButton to `start_conversion` command with all ConversionParams from state
    - Handle conversion result (success/error) in StatusBar
    - _Requirements: 5.3, 9.3, 9.4, 9.5_

- [x] 11. Checkpoint - Ensure frontend compiles and renders correctly
  - Ensure all tests pass, ask the user if questions arise.

- [x] 12. Application packaging and bundling
  - [x] 12.1 Configure Tauri bundling for Windows
    - Configure `tauri.conf.json` for Windows targets (.exe and/or .msix)
    - Bundle Python runtime and `converter.py` sidecar as Tauri sidecar resource
    - Bundle Java runtime (JRE) required by opendataloader-pdf
    - Configure installer to not require admin privileges beyond initial authorization
    - Set up uninstall integration with Windows Apps & Features
    - _Requirements: 10.1, 10.2, 10.3, 10.4, 10.6_

  - [x] 12.2 Configure application startup and resource paths
    - Ensure sidecar Python script resolves to bundled path at runtime
    - Configure JRE path resolution for opendataloader-pdf
    - Verify application starts within 10 seconds target
    - _Requirements: 10.5_

- [x] 13. Final checkpoint - Ensure full build and all tests pass
  - Ensure all tests pass, ask the user if questions arise.

## Notes

- Tasks marked with `*` are optional and can be skipped for faster MVP
- Each task references specific requirements for traceability
- Checkpoints ensure incremental validation
- Property tests validate universal correctness properties from the design document (Properties 1–9)
- Unit tests validate specific examples and edge cases
- Rust property tests use `proptest` crate; TypeScript property tests use `fast-check`
- The Python sidecar is tested primarily via integration tests against actual PDF files
- Packaging tasks (12.x) may require manual verification on Windows machines

## Task Dependency Graph

```json
{
  "waves": [
    { "id": 0, "tasks": ["1.1"] },
    { "id": 1, "tasks": ["1.2", "1.3"] },
    { "id": 2, "tasks": ["2.1", "2.3", "2.5", "2.8"] },
    {
      "id": 3,
      "tasks": ["2.2", "2.4", "2.6", "2.7", "2.9", "4.1", "4.2", "4.3", "5.1"]
    },
    { "id": 4, "tasks": ["4.4", "4.5", "5.2", "6.1"] },
    { "id": 5, "tasks": ["6.2", "6.3"] },
    { "id": 6, "tasks": ["7.1", "7.2", "7.3"] },
    { "id": 7, "tasks": ["7.4"] },
    { "id": 8, "tasks": ["9.1", "9.2", "9.3", "9.4", "9.6"] },
    { "id": 9, "tasks": ["9.5", "9.7", "10.1"] },
    { "id": 10, "tasks": ["10.2"] },
    { "id": 11, "tasks": ["12.1"] },
    { "id": 12, "tasks": ["12.2"] }
  ]
}
```
