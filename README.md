<div align="center">
  <img src="src-tauri/icons/128x128.png" alt="PDF2MD logo" width="96" height="96">
  <h1>PDF2MD</h1>
  <p>A local Windows desktop application for converting PDF documents into Markdown.</p>
</div>

## Overview

PDF2MD is a Tauri application for Windows 10 and Windows 11. It converts a selected PDF into Markdown on the local computer and provides a side-by-side workspace for comparing the original document with the generated result.

> [!IMPORTANT]
> **Platform disclaimer:** PDF2MD has been tested only on Windows 11. Windows 10 is an intended target platform, but it has not yet been verified.

The Markdown file is saved beside the source PDF:

```text
documents/
├── report.pdf
├── report.md
└── report_images/     # Created when the PDF contains extracted images
```

PDF2MD produces Markdown only. HTML and hybrid output modes are not included.

## Features

- Native PDF selection dialog.
- Automatic page-layout and multi-column reading-order detection.
- Optional PDF internal reading order when layout detection gives poor results.
- Page-range selection for partial conversion.
- Password support for encrypted PDFs.
- PNG or JPEG output for extracted images.
- Bold and italic Markdown restoration from embedded font metadata in digital PDFs.
- Automatic local OCR for image-only PDFs, scanned documents, and photographed printed pages.
- Conservative perspective, skew, and illumination correction before OCR.
- Existing Markdown overwrite confirmation.
- Resizable PDF and Markdown comparison panels.
- Markdown source and rendered preview modes.
- Local conversion without uploading documents to an external service.

## Application workflow

1. Select **Upload PDF**.
2. Configure OCR, reading order, page range, password, and image format.
3. Select **Convert to Markdown**.
4. Compare the PDF and Markdown in the resizable workspace.
5. Switch the Markdown panel between **Source** and **Preview** as needed.

If automatic layout detection mixes or reverses columns, return to **Options**, choose **Use PDF internal order**, and convert again.

The default **Auto-detect** OCR mode keeps digital PDFs on the fast parser and switches image-only pages to English OCR. Choose **Always use OCR** for known scans or photographed documents, or **OCR off** when only selectable PDF text should be processed.

## Architecture

```mermaid
flowchart TD
    User["User"] --> UI["React + TypeScript UI"]
    UI -->|"Tauri IPC"| Rust["Tauri + Rust command layer"]
    Rust -->|"Spawns process and passes options"| Python["Python converter sidecar"]
    Python --> Scan{"Image-only page detected?"}
    Scan -->|"No"| ODL["OpenDataLoader PDF fast parser"]
    Scan -->|"Yes"| Prep["Perspective, skew, and lighting correction"]
    Prep --> OCR["Local Docling + EasyOCR backend"]
    OCR --> ODL
    ODL -->|"Uses for fast parsing"| Java["Bundled Java runtime"]
    ODL --> Output["Markdown + extracted images saved beside the PDF"]
    Python -->|"JSON Lines progress and result"| Rust
    Rust -->|"PDF and Markdown preview data"| UI
```

| Layer | Responsibility |
| --- | --- |
| React and TypeScript | Upload, conversion settings, progress, PDF viewer, and Markdown workspace |
| Tauri and Rust | Native dialogs, input validation, process management, file access, and preview IPC |
| Python sidecar | Detects scans, normalizes photographed pages, manages local OCR, and reports structured progress and errors |
| OpenDataLoader PDF, Docling, EasyOCR, and Java | PDF parsing, OCR, reading order, Markdown generation, and image extraction |

## Requirements

For application development:

- Windows 10 or Windows 11, 64-bit.
- Node.js and npm.
- Rust stable with the Windows MSVC toolchain.
- Microsoft Edge WebView2.
- Python 3.13 with the locked OCR runtime and a compatible Java runtime, or the prepared bundled runtimes described in the bundling guide.

The distributable installer includes the required Python and Java runtimes when the bundling directories are prepared correctly.

OCR is local, but its English model files are downloaded on first use and cached under the application's local-data directory. The first OCR conversion therefore requires an internet connection and may take several minutes. Later OCR conversions reuse the cache and can run offline. PDFs and recognized text are never uploaded.

## Development

Install the frontend dependencies:

```powershell
npm install
```

Run the complete Tauri application:

```powershell
npm run tauri dev
```

The frontend can be started independently with `npm run dev`, but conversion commands require the Tauri desktop runtime and will not work in a normal browser tab.

## Testing

Run every automated test suite:

```powershell
npm run test:all
```

Run an individual suite:

```powershell
npm test
npm run test:python
npm run test:rust
```

Run additional build and Rust quality checks:

```powershell
npm run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Building the Windows installer

The installer requires the portable Python environment, Java runtime, and converter sidecar to be bundled with the application. Follow the [Windows bundling guide](src-tauri/BUNDLING.md) before building a release.

After preparing the runtimes, build the NSIS installer:

```powershell
npm run tauri build
```

The generated installer is written to:

```text
src-tauri/target/release/bundle/nsis/
```

## Project structure

```text
pdftomd/
├── src/                         # React and TypeScript frontend
│   ├── components/              # Upload, settings, status, and workspace UI
│   ├── App.tsx                  # Application screen workflow
│   ├── conversion.ts            # Frontend conversion parameter helpers
│   └── workspace.ts             # Preview asset and split-panel helpers
├── src-tauri/
│   ├── src/                     # Rust commands, validation, and sidecar control
│   ├── sidecar/converter.py     # Python conversion entry point
│   ├── icons/                   # Application icon assets
│   ├── BUNDLING.md              # Windows runtime and installer preparation
│   └── tauri.conf.json          # Tauri window and bundle configuration
├── tests/python/                # Python sidecar tests
└── graphify-out/                # Generated codebase knowledge graph
```

## Knowledge graph for developers and AI agents

The generated Graphify map in `graphify-out/` provides scoped codebase navigation. Prefer focused queries over reading the entire graph report:

```powershell
graphify query "How does PDF conversion reach the Markdown workspace?"
graphify explain "start_conversion"
graphify path "App" "converter.py"
```

After modifying source code, refresh the map with:

```powershell
graphify update .
```

## Troubleshooting

### Columns are detected incorrectly

Choose **Use PDF internal order** in the conversion options and run the conversion again. PDF reading order depends on how text and coordinates are stored in the original document.

### A scanned PDF is still converted as images

Return to **Options**, select **Always use OCR**, and convert again. Auto-detection intentionally requires both very little selectable text and a raster image so that blank digital pages do not start the much slower OCR engine.

### OCR takes a long time on first use

The first OCR conversion downloads English layout and recognition models and initializes the CPU pipeline. Keep the application open and check the conversion console for progress. Later conversions reuse the model cache.

### OCR cannot start

Confirm that the first OCR run has internet access and that the local application-data directory is writable. Rebuild development runtimes using the locked requirements in [BUNDLING.md](src-tauri/BUNDLING.md) if the error names a missing Python module.

### Curved book pages are inaccurate

PDF2MD corrects perspective, small rotation, shadows, and uneven lighting, but it does not currently dewarp strongly curved pages near a book gutter. Flatter photographs or scanner-generated PDFs produce better results.

### Bold or italic formatting is still missing

Digital PDFs retain emphasis when their embedded font metadata identifies bold or italic text. Styling may still be absent when text was converted to outlines, uses incorrect font metadata, or simulates bold by drawing glyphs multiple times. Scanned and photographed pages do not contain font metadata, so their OCR output remains plain text.

### The Markdown file cannot be written

Confirm that the PDF's directory is writable and that the existing Markdown file is not open exclusively in another application.

### The application asks before replacing output

PDF2MD will not overwrite an existing sibling `.md` file without confirmation. Accept the prompt to reconvert the document using the same output name.

### The converter runtime is missing during development

Prepare the local or bundled Python and Java environments by following [BUNDLING.md](src-tauri/BUNDLING.md).

## Acknowledgements

Special thanks to:

- [Graphify](https://github.com/safishamsi/graphify) for the interactive codebase knowledge graph and developer navigation tools.
- [OpenDataLoader PDF](https://github.com/opendataloader-project/opendataloader-pdf) for the local PDF parsing, reading-order analysis, Markdown generation, and image extraction engine.
- [Docling](https://github.com/docling-project/docling) for document-layout analysis in the local scanned-PDF pipeline.
- [EasyOCR](https://github.com/JaidedAI/EasyOCR) for local English text recognition on image-only pages.
- [PyMuPDF](https://github.com/pymupdf/PyMuPDF) and [OpenCV](https://github.com/opencv/opencv-python) for PDF rendering and photographed-page preprocessing.
