# Graph Report - pdftomd  (2026-08-15)

## Corpus Check
- 44 files · ~42,031 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 619 nodes · 917 edges · 52 communities (35 shown, 17 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 14 edges (avg confidence: 0.78)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `cec2af47`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- PDF Validation and Ranges
- Desktop Capability Metadata
- Windows Capability Metadata
- Any
- Desktop Permission Types
- Windows Permission Types
- Graphify Build Workflows
- Rust Sidecar Bridge
- React Conversion Interface
- Frontend TypeScript Configuration
- Node Package Configuration
- Python PDF Converter
- Tauri Command Orchestration
- Tooling TypeScript Configuration
- Rust IPC Models
- Windows Runtime Bundling
- Graph Query Navigation
- converter.py
- Webview Entry Shell
- Vite Branding Asset
- High Resolution App Icon
- Standard App Icon
- Small App Icon
- apply_font_spans_to_markdown
- ConverterTests
- start_ocr_server
- emit_progress
- permissions
- webviews
- CapabilityRemote
- desktop-schema.json
- description
- AGENTS.md
- ShellScopeEntryAllowedArg
- Query-First Codebase Workflow
- ShellScopeEntryAllowedArgs
- Value
- Example PDF Document
- Python Converter Sidecar
- Embedded Python Runtime
- Bundled Java Runtime
- NSIS Installer
- OpenDataLoader PDF Package
- Tauri Windows Build
- Embedded WebView2 Bootstrapper
- Windows Installer Bundle

## God Nodes (most connected - your core abstractions)
1. `ConverterTests` - 29 edges
2. `parse_page_range()` - 27 edges
3. `compilerOptions` - 19 edges
4. `validate_pdf_header()` - 17 edges
5. `compilerOptions` - 17 edges
6. `run_ocr_conversion()` - 16 edges
7. `handle_exit()` - 15 edges
8. `main()` - 12 edges
9. `check_file_accessible()` - 12 edges
10. `start_conversion()` - 11 edges

## Surprising Connections (you probably didn't know these)
- `select_pdf_file()` --calls--> `format_file_size()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `select_pdf_file()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `read_pdf_preview()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `read_markdown_output()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs
- `save_markdown_output()` --calls--> `validate_pdf_header()`  [INFERRED]
  src-tauri/src/commands.rs → src-tauri/src/validation.rs

## Import Cycles
- None detected.

## Communities (52 total, 17 thin omitted)

### Community 0 - "PDF Validation and Ranges"
Cohesion: 0.08
Nodes (40): create_temp_file(), format_file_size(), parse_page_range(), Path, PathBuf, Result, String, Vec (+32 more)

### Community 1 - "Desktop Capability Metadata"
Cohesion: 0.14
Nodes (14): description, properties, required, type, Capability, type, default, description (+6 more)

### Community 2 - "Windows Capability Metadata"
Cohesion: 0.05
Nodes (41): description, properties, required, type, Capability, Identifier, default, description (+33 more)

### Community 3 - "Any"
Cohesion: 0.25
Nodes (11): Any, deskew(), normalize_illumination(), normalize_photo(), order_quad(), perspective_correct(), Order four OpenCV points as top-left, top-right, bottom-right, bottom-left., Conservatively flatten a photographed document when a strong page contour exists (+3 more)

### Community 4 - "Desktop Permission Types"
Cohesion: 0.15
Nodes (13): definitions, Identifier, Number, PermissionEntry, Target, description, oneOf, anyOf (+5 more)

### Community 5 - "Windows Permission Types"
Cohesion: 0.06
Nodes (31): anyOf, description, properties, required, type, definitions, CapabilityRemote, Number (+23 more)

### Community 7 - "Rust Sidecar Bridge"
Cohesion: 0.11
Nodes (37): Child, JoinHandle, build_converter_args(), capture_stderr(), finalize_conversion_result(), handle_exit(), image_format_to_str(), ocr_mode_to_str() (+29 more)

### Community 8 - "React Conversion Interface"
Cohesion: 0.07
Nodes (47): App(), WorkspaceState, ConsoleLog(), ConsoleLogProps, ConversionSettings(), ConversionSettingsProps, ConversionWorkspace(), ConversionWorkspaceProps (+39 more)

### Community 9 - "Frontend TypeScript Configuration"
Cohesion: 0.08
Nodes (24): compilerOptions, allowImportingTsExtensions, baseUrl, forceConsistentCasingInFileNames, isolatedModules, jsx, lib, module (+16 more)

### Community 10 - "Node Package Configuration"
Cohesion: 0.06
Nodes (31): dependencies, monaco-editor, react, react-dom, react-markdown, remark-gfm, @tauri-apps/api, devDependencies (+23 more)

### Community 11 - "Python PDF Converter"
Cohesion: 0.14
Nodes (15): configure_ocr_cache(), full_page_assets_from_json(), image_targets(), publish_ocr_output(), Path, Turn image-backed one-cell page wrappers into ordinary Markdown blocks., Restore bold/italic markers atomically; extraction failure remains non-fatal., Return a child environment that keeps all downloaded OCR models app-local. (+7 more)

### Community 12 - "Tauri Command Orchestration"
Cohesion: 0.09
Nodes (36): FileInfo, Response, check_output_file_exists(), read_bytes_limited(), read_markdown_output(), read_output_asset(), read_pdf_preview(), resolve_jre_path() (+28 more)

### Community 13 - "Tooling TypeScript Configuration"
Cohesion: 0.11
Nodes (18): compilerOptions, allowImportingTsExtensions, composite, declaration, forceConsistentCasingInFileNames, isolatedModules, lib, module (+10 more)

### Community 14 - "Rust IPC Models"
Cohesion: 0.21
Nodes (14): ConversionParams, ConversionProgress, ConversionResult, FileInfo, ImageFormat, LogLevel, OcrMode, ReadingOrder (+6 more)

### Community 15 - "Windows Runtime Bundling"
Cohesion: 0.06
Nodes (31): A scanned PDF is still converted as images, Acknowledgements, Application workflow, Architecture, Bold or italic formatting is still missing, Building the Windows installer, Columns are detected incorrectly, Curved book pages are inaccurate (+23 more)

### Community 17 - "converter.py"
Cohesion: 0.17
Nodes (12): build_normalized_pdf(), detect_scan_pages(), extract_digital_font_spans(), infer_font_style(), page_has_raster_image(), parse_selected_pages(), Return zero-based page indexes for the validated page-range syntax., Infer bold and italic from PDF font flags with a conservative name fallback. (+4 more)

### Community 18 - "Webview Entry Shell"
Cohesion: 0.67
Nodes (3): PDF Converter HTML Shell, React Root Mount Point, Vite TypeScript Entry Point

### Community 19 - "Vite Branding Asset"
Cohesion: 0.67
Nodes (3): Amber to Orange Gradient, Cyan to Violet Gradient, Vite Logo Asset

### Community 28 - "apply_font_spans_to_markdown"
Cohesion: 0.16
Nodes (18): Match, Pattern, apply_font_spans_to_markdown(), classify_password_error(), find_span_match(), flexible_span_pattern(), FontSpan, markdown_code_ranges() (+10 more)

### Community 30 - "start_ocr_server"
Cohesion: 0.19
Nodes (13): CalledProcessError, deque, Popen, attach_ocr_server_diagnostics(), drain_server_output(), Select an available loopback TCP port., Drain OCR server output so its pipe cannot block., Start the local English EasyOCR backend and wait until it is healthy. (+5 more)

### Community 31 - "emit_progress"
Cohesion: 0.16
Nodes (19): Namespace, build_convert_kwargs(), convert_with_progress(), emit(), emit_complete(), emit_error(), emit_progress(), main() (+11 more)

### Community 32 - "permissions"
Cohesion: 0.20
Nodes (10): $ref, description, items, type, uniqueItems, description, items, type (+2 more)

### Community 33 - "webviews"
Cohesion: 0.20
Nodes (10): type, webviews, windows, items, description, items, type, description (+2 more)

### Community 34 - "CapabilityRemote"
Cohesion: 0.25
Nodes (8): description, properties, required, type, CapabilityRemote, urls, description, type

### Community 35 - "desktop-schema.json"
Cohesion: 0.40
Nodes (4): anyOf, description, $schema, title

### Community 36 - "description"
Cohesion: 0.50
Nodes (4): default, description, type, description

### Community 38 - "ShellScopeEntryAllowedArg"
Cohesion: 0.67
Nodes (3): ShellScopeEntryAllowedArg, anyOf, description

### Community 40 - "ShellScopeEntryAllowedArgs"
Cohesion: 0.67
Nodes (3): ShellScopeEntryAllowedArgs, anyOf, description

### Community 41 - "Value"
Cohesion: 0.67
Nodes (3): Value, anyOf, description

## Knowledge Gaps
- **208 isolated node(s):** `name`, `private`, `version`, `type`, `dev` (+203 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **17 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `definitions` connect `Desktop Permission Types` to `Desktop Capability Metadata`, `CapabilityRemote`, `desktop-schema.json`, `ShellScopeEntryAllowedArg`, `ShellScopeEntryAllowedArgs`, `Value`?**
  _High betweenness centrality (0.009) - this node is a cross-community bridge._
- **Why does `definitions` connect `Windows Permission Types` to `Windows Capability Metadata`?**
  _High betweenness centrality (0.009) - this node is a cross-community bridge._
- **Are the 5 inferred relationships involving `validate_pdf_header()` (e.g. with `read_markdown_output()` and `read_pdf_preview()`) actually correct?**
  _`validate_pdf_header()` has 5 INFERRED edges - model-reasoned connections that need verification._
- **What connects `name`, `private`, `version` to the rest of the system?**
  _250 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `PDF Validation and Ranges` be split into smaller, more focused modules?**
  _Cohesion score 0.08140610545790934 - nodes in this community are weakly interconnected._
- **Should `Desktop Capability Metadata` be split into smaller, more focused modules?**
  _Cohesion score 0.14285714285714285 - nodes in this community are weakly interconnected._
- **Should `Windows Capability Metadata` be split into smaller, more focused modules?**
  _Cohesion score 0.05121951219512195 - nodes in this community are weakly interconnected._