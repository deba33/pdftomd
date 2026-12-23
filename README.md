<div align="center">
  <img src="assets/icons/128x128.png" alt="PDF2MD logo" width="96" height="96">
  <h1>PDF2MD</h1>
  <p>A native Windows desktop app that converts PDF documents into Markdown, locally.</p>
</div>

## Overview

PDF2MD converts a PDF into Markdown on your computer and shows the original and the result side by side. It is written entirely in Rust: the window is drawn with [GPUI](https://github.com/zed-industries/gpui) and [GPUI Kit](https://gpui-kit.com), and PDFs are read with [PDFium](https://pdfium.googlesource.com/pdfium/).

> [!IMPORTANT]
> Version 0.2 is a rewrite of the earlier Tauri + Python app (0.1.x) in Rust. OCR, table and formula recognition run locally with ONNX models that the app downloads on first use.

The Markdown file is saved beside the source PDF:

```text
documents/
├── report.pdf
├── report.md
└── report_images/     # Created when the PDF contains images
```

## Features

- Start screen with drag and drop, **Choose PDF…** (Ctrl+O) and recent files.
- Fast PDF viewer that renders only the visible pages, with zoom.
- Reading order with column detection (recursive XY-cut), or the PDF's own order.
- Headings from font sizes, bold/italic, bullet and numbered lists, code blocks, de-hyphenation, and removal of repeated headers, footers and page numbers.
- Embedded images saved as PNG or JPEG and linked from the Markdown.
- **OCR for scanned and photographed pages** with PP-OCRv6 small (50 languages), offered automatically when a PDF has scanned pages.
- **Tables** found by PP-DocLayout_plus-L and rebuilt as Markdown tables with SLANet_plus, in digital and scanned PDFs (optional models).
- **Formulas** converted to LaTeX (`$$ … $$`) with pix2text-mfr (optional model); charts and figures without embedded images are cropped from the page.
- While converting, the page being read is highlighted and the Markdown appears as pages finish.
- Page ranges (`1-5, 8`) and password-protected PDFs.
- Markdown editor with line numbers and syntax highlighting, a rendered preview, Copy and Show in folder. Edits are saved with Ctrl+S.
- Progress, time left and Cancel while converting; a log of every step.
- Light and dark themes (Ctrl+Shift+L), following the system on first run.

## Installation

Requirements: 64-bit Windows 10 (version 1809 or later) or Windows 11. A DirectX 12 GPU is optional.

1. Download `PDF2MD-<version>-setup.exe` from the [Releases](https://github.com/deba33/pdftomd/releases) page.
2. Run it. By default it installs for the current user only and needs no administrator rights; choose **Install for all users** in the first dialog to install into `Program Files` instead.
3. Pick the optional extras: a desktop shortcut, and **Convert with PDF2MD** in the right-click menu of PDF files.
4. Start PDF2MD from the Start menu. The OCR models are downloaded the first time a PDF needs them.

Upgrading: run the newer setup; it replaces the installed version and keeps your settings and models.

Uninstalling: **Settings › Apps › Installed apps › PDF2MD › Uninstall**. The uninstaller asks whether to also delete the downloaded models and settings (`%LOCALAPPDATA%\PDF2MD` and `%APPDATA%\PDF2MD`).

Unattended installs, from a command prompt:

```bat
:: current user, no prompts, with the right-click menu entry
PDF2MD-0.2.0-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER /TASKS="pdfcontextmenu"

:: all users (run as administrator), with a desktop shortcut too
PDF2MD-0.2.0-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /ALLUSERS /TASKS="desktopicon,pdfcontextmenu"

:: choose the folder and write a log
PDF2MD-0.2.0-setup.exe /VERYSILENT /DIR="D:\Apps\PDF2MD" /LOG="%TEMP%\pdf2md-setup.log"

:: silent uninstall (current-user install)
"%LOCALAPPDATA%\Programs\PDF2MD\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES
```

A portable build, `PDF2MD-<version>-win-x64.zip`, is also published: unzip it anywhere and run `PDF2MD.exe`.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O | Open a PDF |
| Ctrl+Enter | Convert to Markdown |
| Ctrl+S | Save edits to the Markdown file |
| Ctrl+W | Close the PDF |
| Ctrl+Shift+L | Switch light/dark theme |

## OCR models

Models are downloaded once into `%LOCALAPPDATA%\PDF2MD\models` (or `PDFTOMD_MODELS_DIR`), pinned to exact revisions and checked by size and SHA-256. The app offers them when a PDF needs OCR; **Get models…** / **Manage models…** under OCR opens the same dialog.

| Pack | Models | Size | Licence | Used for |
| --- | --- | --- | --- | --- |
| Text recognition | PP-OCRv6 small det + rec | ≈ 31 MB | Apache-2.0 | Scanned pages |
| Layout and tables (optional) | PP-DocLayout_plus-L, SLANet_plus | ≈ 138 MB | Apache-2.0 | Tables, figures, titles, headers/footers |
| Math formulas (optional) | pix2text-mfr 1.5 | ≈ 120 MB | MIT | Formula images → LaTeX |

Models run with ONNX Runtime on the computer itself; no document leaves it.

### GPU acceleration

When the computer has a DirectX 12 GPU (NVIDIA, AMD or Intel, on Windows 10 or 11), the models run on it through DirectML; otherwise they run on the CPU. Nothing needs installing: the GPU is detected when the app starts, and a model that can't run on the GPU falls back to the CPU automatically. **Use the GPU when available** in the models dialog turns it off. The status bar shows which device is in use.

The GPU pays off on longer documents: on an RTX 4050 laptop, 60 pages with tables converted in 29 s on the GPU against 42 s on the CPU, while very short jobs are dominated by the GPU's one-time setup (about 4 s).

## Architecture

```mermaid
flowchart LR
    UI["pdftomd (GPUI app)"] -->|"PageRenderer thread"| Render["Page images for the viewer"]
    UI -->|"conversion thread + progress channel"| Core["pdftomd-core"]
    Core --> Extract["extract: PDFium text layer + images"]
    Core -->|"PageAnalyzer"| Ocr["pdftomd-ocr: OCR, layout, tables, formulas"]
    Extract --> Layout["layout: reading order, blocks, headings"]
    Ocr --> Layout
    Layout --> Md["markdown: CommonMark/GFM output"]
    Md --> Files["report.md + report_images/"]
```

| Crate | Responsibility |
| --- | --- |
| `crates/pdftomd-core` | PDF loading, text and image extraction, reading order, Markdown rendering, applying OCR/layout results, validation |
| `crates/pdftomd-ocr` | Model catalogue and downloads; ONNX inference for text detection/recognition, layout, table structure and formulas |
| `crates/pdftomd-app` | The desktop window: title bar, options, PDF viewer, editor/preview, models dialog, log, status, themes |
| `installer/` | Inno Setup script for the Windows installer |
| `scripts/` | PDFium download and release packaging |

The UI design lives in `.design/ui_design.figcraft` (FigCraft), with light and dark versions of every screen.

## Development

Requirements: Windows 10 or 11, Rust 1.92 or newer, and Visual Studio 2022 Build Tools with the C++ workload.

```sh
# once: download PDFium into vendor/pdfium (Git Bash)
sh scripts/fetch-pdfium.sh

# run the app (optionally with a PDF to open)
cargo run -p pdftomd
cargo run -p pdftomd -- "D:\path\to\file.pdf"

# tests (the model tests skip unless the models are in target/test-models)
cargo run -p pdftomd-ocr --example models -- download text layout math   # with PDFTOMD_MODELS_DIR=target/test-models
cargo test --workspace

# convert from the command line with OCR, tables and formulas (writes the .md beside the PDF, replacing it)
cargo run --release -p pdftomd-ocr --example convert -- "D:\path\to\file.pdf" --pages 1-10 --ocr auto

# CPU-only command-line run: add --cpu to the convert example
```

### Building the installer

The installer is made with [Inno Setup 6](https://jrsoftware.org/isinfo.php) from `installer/pdf2md.iss`; `scripts/package.ps1` builds the release, stages the files and runs it.

```powershell
# once: install Inno Setup 6 (or set INNO_SETUP to the folder holding ISCC.exe)
winget install --id JRSoftware.InnoSetup -e

# once: PDFium (Git Bash)
sh scripts/fetch-pdfium.sh

# build the release, the installer and the portable zip
pwsh scripts\package.ps1

# variants
pwsh scripts\package.ps1 -SkipInstaller   # zip only, no Inno Setup needed
pwsh scripts\package.ps1 -SkipBuild       # reuse the existing target\release build
```

Outputs in `dist\`:

| File | What it is |
| --- | --- |
| `PDF2MD-<version>-setup.exe` | Installer: per-user or all-users install, Start menu entry, optional desktop shortcut and PDF right-click entry, uninstaller |
| `PDF2MD-<version>-win-x64.zip` | Portable build |
| `PDF2MD-<version>-win-x64\` | The staged files: `PDF2MD.exe`, `pdfium.dll`, `DirectML.dll`, `README.txt`, `licenses\` |

The version comes from `[workspace.package] version` in `Cargo.toml`. To release a new version:

```powershell
# 1. bump the version in Cargo.toml, e.g. version = "0.3.0", then
cargo build --release -p pdftomd
pwsh scripts\package.ps1 -SkipBuild

# 2. tag and push
git commit -am "chore: release 0.3.0"
git tag v0.3.0
git push origin main --tags

# 3. publish dist\PDF2MD-0.3.0-setup.exe and dist\PDF2MD-0.3.0-win-x64.zip as a GitHub release
gh release create v0.3.0 dist\PDF2MD-0.3.0-setup.exe dist\PDF2MD-0.3.0-win-x64.zip --title "PDF2MD 0.3.0" --generate-notes
```

Keep the `AppId` in `installer/pdf2md.iss` unchanged between releases, so a new setup upgrades the installed version instead of installing a second copy.

PDFium is found in this order: `PDFTOMD_PDFIUM_DIR`, a `pdfium` folder beside the executable, the executable's folder, then `vendor/pdfium/bin` in the checkout.

## Roadmap

1. Optional high-quality mode with a vision-language OCR model (PaddleOCR-VL).
2. Code signing for the installer and executable.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, tests, code style and the pull request process.

## License

PDF2MD is free and open source under the [MIT License](LICENSE): you may use, copy, modify and distribute it, including in commercial work, as long as the licence notice is kept.

Third-party components keep their own licences: PDFium (BSD-3-Clause and Apache-2.0), ONNX Runtime (MIT), GPUI and GPUI Kit (Apache-2.0), the PaddleOCR models (Apache-2.0) and pix2text-mfr (MIT).
