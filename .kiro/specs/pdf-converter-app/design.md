# Design Document: PDF Converter App

## Overview

This document describes the technical design for a Tauri-based desktop application that converts PDF files to Markdown, HTML, or hybrid MD+HTML format. The application uses the opendataloader-pdf library (a Java-based parser with a Python wrapper) as the conversion backend, orchestrated through Tauri's Rust layer.

### Key Design Decisions

1. **Tauri 2.0 with React frontend**: Tauri provides a lightweight, secure desktop runtime using the system WebView. React is chosen for the frontend for its component model and ecosystem maturity.
2. **Python sidecar for conversion**: Since opendataloader-pdf is a Python package wrapping a Java library, the Rust backend spawns a Python sidecar process to execute conversions. This isolates the conversion runtime from the Tauri process.
3. **IPC-based communication**: The React frontend communicates with the Rust backend via Tauri's `invoke` IPC mechanism. The Rust backend manages file system operations, validation, and orchestrates the Python sidecar.
4. **Streaming console output**: The Python sidecar streams progress messages to the Rust backend via stdout, which relays them to the frontend via Tauri events for real-time console log display.

### Research Findings

- **opendataloader-pdf** is written in Java with thin Python and Node.js wrappers. The primary Python API is `opendataloader_pdf.convert()` accepting input paths, output directory, and format configuration. It requires a bundled Java runtime (JRE).
- **Tauri 2.0** architecture uses Rust for system operations (file I/O, process management) and a WebView for the UI. Frontend-to-backend communication uses typed IPC commands.
- The library supports Markdown, JSON (with bounding boxes), and HTML output formats with image extraction capabilities.

## Architecture

```mermaid
graph TB
    subgraph "Tauri Application"
        subgraph "Frontend (WebView)"
            UI[React UI Components]
            State[Application State]
        end

        subgraph "Rust Backend (Core)"
            IPC[IPC Command Handlers]
            FileOps[File System Operations]
            Validator[Input Validation]
            ProcessMgr[Sidecar Process Manager]
        end

        subgraph "Python Sidecar"
            Converter[opendataloader-pdf API]
            JRE[Bundled Java Runtime]
        end
    end

    UI -->|invoke| IPC
    IPC --> FileOps
    IPC --> Validator
    IPC --> ProcessMgr
    ProcessMgr -->|spawn/stdin| Converter
    Converter -->|stdout/stderr| ProcessMgr
    ProcessMgr -->|events| UI
    Converter --> JRE
```

### Communication Flow

```mermaid
sequenceDiagram
    participant UI as React Frontend
    participant Rust as Rust Backend
    participant Python as Python Sidecar

    UI->>Rust: invoke("select_pdf_file")
    Rust->>Rust: Open file dialog, validate PDF
    Rust-->>UI: FileInfo { name, size, page_count }

    UI->>Rust: invoke("start_conversion", params)
    Rust->>Rust: Validate parameters, create output folders
    Rust->>Python: Spawn sidecar with args
    Python-->>Rust: stdout: progress lines
    Rust-->>UI: event: "conversion-progress"
    Python-->>Rust: exit code 0
    Rust-->>UI: event: "conversion-complete"
```

### Layered Architecture

| Layer        | Technology                  | Responsibility                                     |
| ------------ | --------------------------- | -------------------------------------------------- |
| Presentation | React + TypeScript          | UI rendering, user interaction, state management   |
| IPC Bridge   | Tauri Commands              | Type-safe frontend-backend communication           |
| Application  | Rust                        | Validation, file operations, process orchestration |
| Conversion   | Python + opendataloader-pdf | PDF parsing, format conversion, image extraction   |
| Runtime      | Java (JRE)                  | Core PDF parsing engine used by opendataloader-pdf |

## Components and Interfaces

### Frontend Components

#### `App` (Root Component)

- Manages global application state
- Orchestrates layout of child components

#### `FileSelector`

- Renders file picker trigger button
- Displays selected file info (name, formatted size)
- Invokes `select_pdf_file` Tauri command

#### `ConversionSettings`

- Contains format selection (radio group: MD, HTML, Hybrid)
- Page range input with validation feedback
- Password input (masked)
- Image format selector (radio group: PNG, JPEG, WebP)
- Image quality selector (radio group: 50%, 75%, 90%, 100%)
- Output folder name input

#### `ConvertButton`

- Enabled/disabled based on validation state
- Triggers `start_conversion` command
- Shows spinner during conversion

#### `ConsoleLog`

- Toggle control for visibility
- Scrollable log display area
- Receives messages via Tauri event listener

#### `StatusBar`

- Displays success/error messages after conversion

### Rust Backend Commands

```typescript
// TypeScript interface definitions (frontend perspective)

interface FileInfo {
  name: string;
  size: number;
  sizeFormatted: string;
  pageCount: number;
}

interface ConversionParams {
  filePath: string;
  outputFormat: "markdown" | "html" | "hybrid";
  pageRange: string | null; // null = all pages
  password: string | null;
  imageFormat: "png" | "jpeg" | "webp";
  imageQuality: number; // 50, 75, 90, or 100
  outputFolderName: string;
}

interface ConversionResult {
  success: boolean;
  outputPath: string;
  error: string | null;
}

// Tauri IPC Commands
declare function invoke(cmd: "select_pdf_file"): Promise<FileInfo>;
declare function invoke(
  cmd: "start_conversion",
  args: { params: ConversionParams },
): Promise<ConversionResult>;
declare function invoke(
  cmd: "validate_page_range",
  args: { range: string; maxPages: number },
): Promise<ValidationResult>;
declare function invoke(
  cmd: "validate_output_folder",
  args: { name: string },
): Promise<ValidationResult>;
```

### Rust Backend Modules

#### `commands.rs` — IPC Command Handlers

- `select_pdf_file()`: Opens native file dialog, validates PDF header, returns file metadata
- `start_conversion()`: Orchestrates the full conversion workflow
- `validate_page_range()`: Parses and validates page range syntax
- `validate_output_folder()`: Checks for invalid Windows path characters

#### `validation.rs` — Input Validation

- `validate_pdf_header(path)`: Reads first 5 bytes, checks for `%PDF-` signature
- `parse_page_range(input, max_pages)`: Parses page range notation into a sorted, deduplicated list of page numbers
- `validate_folder_name(name)`: Checks against Windows reserved characters (`<>:"/\|?*`)
- `format_file_size(bytes)`: Formats bytes to human-readable string (B, KB, MB)

#### `sidecar.rs` — Python Process Management

- `spawn_converter(config)`: Spawns Python sidecar with conversion parameters
- `stream_output(child_process, event_emitter)`: Reads stdout line-by-line, emits Tauri events
- `handle_exit(exit_code)`: Maps exit codes to user-facing error messages

#### `file_ops.rs` — File System Operations

- `create_output_structure(base_path, folder_name)`: Creates output folder and image subfolder
- `check_folder_exists(path)`: Checks for existing output folder (for overwrite prompt)
- `check_file_accessible(path)`: Verifies file is not locked and is readable

### Python Sidecar Script

#### `converter.py` — Conversion Entry Point

- Accepts CLI arguments: input file, output dir, format, page range, password, image format, image quality
- Invokes `opendataloader_pdf.convert()` with appropriate parameters
- Prints structured progress messages to stdout (JSON lines format)
- Exits with code 0 on success, non-zero on failure with error details on stderr

## Data Models

### Application State (Frontend)

```typescript
interface AppState {
  // File state
  selectedFile: FileInfo | null;

  // Settings state
  outputFormat: "markdown" | "html" | "hybrid";
  pageRange: string;
  password: string;
  imageFormat: "png" | "jpeg" | "webp";
  imageQuality: 50 | 75 | 90 | 100;
  outputFolderName: string;

  // Validation state
  pageRangeError: string | null;
  folderNameError: string | null;

  // Conversion state
  isConverting: boolean;
  conversionResult: ConversionResult | null;

  // Console log state
  consoleVisible: boolean;
  consoleMessages: ConsoleMessage[];
}

interface ConsoleMessage {
  timestamp: number;
  level: "info" | "warning" | "error";
  message: string;
}

interface FileInfo {
  name: string;
  size: number;
  sizeFormatted: string;
  pageCount: number;
  path: string;
}

interface ValidationResult {
  valid: boolean;
  error: string | null;
}
```

### Rust Data Structures

```rust
#[derive(Debug, Serialize, Deserialize)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    pub size_formatted: String,
    pub page_count: u32,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConversionParams {
    pub file_path: String,
    pub output_format: OutputFormat,
    pub page_range: Option<String>,
    pub password: Option<String>,
    pub image_format: ImageFormat,
    pub image_quality: u8,
    pub output_folder_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum OutputFormat {
    Markdown,
    Html,
    Hybrid,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConversionResult {
    pub success: bool,
    pub output_path: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConversionProgress {
    pub timestamp: u64,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}
```

### Python Sidecar CLI Interface

```
converter.py \
  --input <pdf_path> \
  --output-dir <output_folder_path> \
  --format <markdown|html|hybrid> \
  [--pages <page_range_string>] \
  [--password <password>] \
  --image-format <png|jpeg|webp> \
  --image-quality <50|75|90|100>
```

#### Stdout Progress Format (JSON Lines)

```json
{"type": "progress", "level": "info", "message": "Starting conversion..."}
{"type": "progress", "level": "info", "message": "Processing page 1 of 10..."}
{"type": "progress", "level": "warning", "message": "Image extraction failed for page 3, skipping..."}
{"type": "complete", "output_path": "C:\\Users\\...\\output\\document.md"}
{"type": "error", "message": "Invalid password for encrypted PDF"}
```

## Correctness Properties

_A property is a characteristic or behavior that should hold true across all valid executions of a system—essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees._

### Property 1: File size formatting correctness

_For any_ non-negative integer byte count, the `format_file_size` function SHALL return a string where: values under 1024 display as "{n} bytes", values from 1024 to 1,048,575 display as "{n.xx} KB", and values 1,048,576 and above display as "{n.xx} MB", with the numeric portion rounded to two decimal places and accurately representing the input value.

**Validates: Requirements 1.2**

### Property 2: PDF header validation

_For any_ byte sequence of at least 5 bytes, the `validate_pdf_header` function SHALL return `true` if and only if the first 5 bytes are the ASCII encoding of "%PDF-".

**Validates: Requirements 1.4**

### Property 3: Page range parsing round-trip

_For any_ valid combination of individual page numbers and ranges (where each number is between 1 and max_pages inclusive, and each range a-b has a ≤ b), the `parse_page_range` function SHALL return a sorted, deduplicated list containing exactly those page numbers specified by the input, regardless of whitespace around numbers and commas.

**Validates: Requirements 3.2, 3.3, 3.4**

### Property 4: Invalid page range rejection

_For any_ page range string that contains non-numeric characters (other than commas, hyphens, and whitespace), or contains a reversed range (a > b), or references page numbers less than 1 or greater than max_pages, the `parse_page_range` function SHALL return an error result and never produce a valid page list.

**Validates: Requirements 3.6, 3.7**

### Property 5: Console message retention across toggle

_For any_ sequence of console messages accumulated during a conversion, toggling the console log off and then back on SHALL result in all previously accumulated messages being present and in their original order.

**Validates: Requirements 5.4**

### Property 6: Output folder name derivation

_For any_ valid PDF file path, the default output folder name SHALL equal the file's base name (filename without the .pdf extension), preserving all characters from the original filename.

**Validates: Requirements 8.1**

### Property 7: Invalid folder name character detection

_For any_ string containing at least one Windows-invalid path character (any of `< > : " / \ | ? *`), the `validate_folder_name` function SHALL return an error. Conversely, for any string composed entirely of characters valid for Windows folder names and within 200 characters, it SHALL return success.

**Validates: Requirements 8.3**

### Property 8: Output filename derivation

_For any_ valid PDF source filename and selected output format, the converted output filename SHALL equal the source base name (without .pdf extension) concatenated with the correct extension: ".md" for Markdown, ".html" for HTML, or both ".md" and ".html" files for hybrid format.

**Validates: Requirements 8.6**

### Property 9: Convert button enable logic

_For any_ combination of application state values, the Convert button SHALL be enabled if and only if: a valid PDF file is loaded (non-null selectedFile), the page range has no validation error, and the output folder name has no validation error.

**Validates: Requirements 9.1**

## Error Handling

### Error Categories

| Category            | Source                   | User-Facing Behavior                                          |
| ------------------- | ------------------------ | ------------------------------------------------------------- |
| File Access         | File system (Rust)       | "File is inaccessible: [reason]"                              |
| Invalid PDF         | Header validation (Rust) | "Not a recognized PDF format"                                 |
| Page Range Syntax   | Parser (Rust)            | "Invalid page range: expected format like '1-5' or '1, 3, 7'" |
| Page Out of Range   | Validator (Rust)         | "Pages must be between 1 and {N}"                             |
| Invalid Folder Name | Validator (Rust)         | "Folder name contains invalid characters: {chars}"            |
| Password Required   | Converter (Python)       | "This PDF is password-protected. Please provide a password."  |
| Wrong Password      | Converter (Python)       | "Invalid password for this PDF"                               |
| Conversion Failure  | Converter (Python)       | "Conversion failed: {detail from backend}"                    |
| Image Extraction    | Converter (Python)       | Logged to console; conversion continues                       |

### Error Flow

```mermaid
graph TD
    A[Error Occurs] --> B{Error Source?}
    B -->|Rust Validation| C[Return Result::Err to Frontend]
    B -->|Python Sidecar| D[Parse stderr/exit code]
    C --> E[Display Error in UI StatusBar]
    D --> F{Severity?}
    F -->|Fatal| G[Stop conversion, display error]
    F -->|Warning| H[Log to console, continue]
    G --> E
```

### Error Handling Principles

1. **Fail fast on validation**: All input validation happens in the Rust layer before spawning the Python sidecar. Invalid inputs never reach the converter.
2. **Graceful degradation for images**: If a single image fails to extract, the error is logged and remaining images are processed.
3. **Structured error propagation**: The Python sidecar uses exit codes and structured JSON error output for the Rust layer to parse and relay to the frontend.
4. **User-friendly messages**: Technical error details are translated to actionable messages. Original details are available in the console log.

### Exit Code Convention (Python Sidecar)

| Exit Code | Meaning                             |
| --------- | ----------------------------------- |
| 0         | Success                             |
| 1         | General conversion error            |
| 2         | Password required for encrypted PDF |
| 3         | Invalid password                    |
| 4         | File read error                     |
| 5         | Output write error                  |

## Testing Strategy

### Unit Tests

Unit tests cover specific examples, edge cases, and component behavior:

- **File size formatting**: Boundary values (0, 1023, 1024, 1048575, 1048576), typical values
- **PDF header validation**: Valid PDF headers, non-PDF files, files shorter than 5 bytes
- **Page range parsing**: Empty input, single page, single range, overlapping ranges, duplicate pages
- **Folder name validation**: Valid names, names with each invalid character, empty string, max length
- **Output format mapping**: All three format-to-extension mappings
- **Console state**: Toggle on/off, message accumulation, clear on new conversion, 10,000 line cap
- **Convert button state**: Various combinations of valid/invalid states
- **Default values**: Verify all default settings (Markdown, PNG, 90%, console off)

### Property-Based Tests

Property-based tests verify universal correctness properties using generated inputs. Each property test runs a minimum of 100 iterations with randomized inputs.

**Library**: [fast-check](https://github.com/dubzzz/fast-check) for TypeScript frontend logic, [proptest](https://github.com/proptest-rs/proptest) for Rust backend logic.

**Configuration**: Minimum 100 iterations per property.

**Tag format**: `Feature: pdf-converter-app, Property {number}: {property_text}`

| Property                         | Module               | Generator Strategy                                                |
| -------------------------------- | -------------------- | ----------------------------------------------------------------- |
| 1: File size formatting          | Rust `validation.rs` | `u64` arbitrary values                                            |
| 2: PDF header validation         | Rust `validation.rs` | Random byte arrays (5+ bytes), with/without "%PDF-" prefix        |
| 3: Page range parsing            | Rust `validation.rs` | Random lists of (page_number, range) tuples within valid bounds   |
| 4: Invalid page range rejection  | Rust `validation.rs` | Strings with invalid chars, reversed ranges, out-of-bound numbers |
| 5: Console message retention     | TS state logic       | Random arrays of ConsoleMessage objects                           |
| 6: Output folder name derivation | Rust `file_ops.rs`   | Random valid Windows filenames with .pdf extension                |
| 7: Invalid folder name chars     | Rust `validation.rs` | Random strings with/without invalid Windows path characters       |
| 8: Output filename derivation    | Rust `file_ops.rs`   | Random filenames × 3 output formats                               |
| 9: Convert button enable         | TS state logic       | Random AppState objects with various validation combinations      |

### Integration Tests

Integration tests verify end-to-end behavior with the actual Python sidecar:

- **Happy path conversion**: Load a known PDF, convert to each format, verify output files
- **Password-protected PDF**: Test with correct/incorrect/missing passwords
- **Image extraction**: Verify images are saved in correct format and location
- **Error scenarios**: Corrupted PDF, missing file, permission errors
- **Console output streaming**: Verify messages are received in real-time during conversion

### Smoke Tests

Smoke tests verify packaging and installation:

- Installer builds successfully for .exe and/or .msix
- Installation on clean Windows 10/11 succeeds
- Application launches within 10 seconds
- Conversion works without separate Java or Python installation
- Uninstall removes all files
