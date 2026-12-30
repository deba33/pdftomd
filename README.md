<p align="center">
  <img src="assets/icons/128x128.png" alt="PDF2MD logo" width="128" height="128">
</p>

<h1 align="center">PDF2MD</h1>

<p align="center">
    A native Windows desktop app that converts PDF documents into Markdown, locally.
</p>

<p align="center">
<a href="https://get.microsoft.com/installer/download/9np0t8p0rr98?referrer=appbadge" target="_self" >
	<img src="https://get.microsoft.com/images/en-us%20light.svg" width="200"/>
</a>
</p>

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

- Four simple screens: **Home** (drop a PDF or pick one, plus recent conversions), **Options**, **Converting** and **Done**.
- Recent conversions list only files whose Markdown still sits beside the PDF; click one to see it again.
- Reading order with column detection (recursive XY-cut), or the PDF's own order.
- Headings from font sizes, bold/italic, bullet and numbered lists, code blocks, de-hyphenation, and removal of repeated headers, footers and page numbers.
- Embedded images saved beside the Markdown and linked from it.
- **OCR for scanned and photographed pages** with PP-OCRv6 small, offered automatically when a PDF has scanned pages.
- **Language detection** for every page, and **95 OCR languages** you can search in Settings. English, Chinese, Japanese, Spanish, French and Portuguese use the main model; most others use one of 10 PaddleOCR script models (about 8 MB each): Latin, Cyrillic, East Slavic, Devanagari, Arabic, Korean, Greek, Thai, Tamil and Telugu. One download covers every language in its script. Languages PaddleOCR has no model for (Bengali, Assamese, Malayalam, Kannada, Gujarati, Punjabi, Odia, Sinhala, Hebrew, Georgian, Armenian, Amharic, Burmese, Khmer, Lao, Tibetan and Manipuri) are read by Tesseract models, marked **Basic quality**: good on clean printed pages, weaker on poor scans and photos. On Auto, each scanned page is read with whichever installed model reads it best.
- **Tables** rebuilt as Markdown tables (PP-DocLayout_plus-L and SLANet_plus) and **formulas** as LaTeX (pix2text-mfr), both optional models.
- While converting: the region being read on the current page, progress with time left, steps, and a log that can be hidden.
- Done screen: the PDF beside the raw Markdown, with **Open in** your editor (VS Code, Notepad++, Sublime Text, Notepad, the system default or any program), Copy and Show in folder.
- Page ranges (`1-5, 8`) and password-protected PDFs.
- GPU acceleration through DirectML when a DirectX 12 GPU is present.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O | Open a PDF |
| Ctrl+Enter | Convert to Markdown (Options screen) |
| Alt+Home | Back to Home |

## OCR models

Models are downloaded once into `%LOCALAPPDATA%\PDF2MD\models` (or `PDFTOMD_MODELS_DIR`), pinned to exact revisions and checked by size and SHA-256. The app asks for the text model when a PDF needs OCR; everything else is installed from **Settings** (the gear in the title bar).

| Pack | Models | Size | Licence | Used for |
| --- | --- | --- | --- | --- |
| Text recognition | PP-OCRv6 small det + rec | ≈ 31 MB | Apache-2.0 | Scanned pages |
| Languages (optional) | Latin, Cyrillic, East Slavic, Devanagari, Arabic, Korean, Greek, Thai, Tamil and Telugu PP-OCRv5 mobile rec | ≈ 8 MB each (Korean 13 MB) | Apache-2.0 | About 90 languages |
| Basic-quality languages (optional) | Tesseract `tessdata_best` models, run by [tesseroxide](https://github.com/cafercangundogdu/tesseroxide) (a pure-Rust port of Tesseract) | 4–17 MB each | Apache-2.0 | 17 languages PaddleOCR has no model for |
| Layout and tables (optional) | PP-DocLayout_plus-L, SLANet_plus | ≈ 138 MB | Apache-2.0 | Tables, figures, titles, headers/footers |
| Math formulas (optional) | pix2text-mfr 1.5 | ≈ 120 MB | MIT | Formula images → LaTeX |

Models run with ONNX Runtime on the computer itself; no document leaves it.

### GPU acceleration

When the computer has a DirectX 12 GPU (NVIDIA, AMD or Intel, on Windows 10 or 11), the models run on it through DirectML; otherwise they run on the CPU. Nothing needs installing: the GPU is detected when the app starts, and a model that can't run on the GPU falls back to the CPU automatically. **Use the GPU when available** in Settings turns it off. The status bar shows which device is in use.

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
| `crates/pdftomd-app` | The desktop window: the Home, Options, Converting and Done screens, Settings, the PDF viewer and Markdown view |
| `installer/` | Inno Setup script for the Windows installer |
| `scripts/` | PDFium download and packaging |

The UI follows the dark design in `.design/ui_design.figcraft` (FigCraft, page "v2 — Dark").

## Building from source

PDF2MD is distributed as source code only; no prebuilt binaries or installers are published. Build it yourself with the steps below.

### 1. Install the tools

Requirements: 64-bit Windows 10 (version 1809 or later) or Windows 11.

```powershell
# Git
winget install --id Git.Git -e

# Visual Studio 2022 Build Tools with the C++ workload (needed by the Rust compiler on Windows)
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

# Rust (rustup), then open a new terminal
winget install --id Rustlang.Rustup -e
rustup default stable
```

Rust 1.92 or newer is required (`rustc --version`).

### 2. Get the code and PDFium

```powershell
git clone https://github.com/deba33/pdftomd.git
cd pdftomd

# downloads PDFium into vendor\pdfium
powershell -ExecutionPolicy Bypass -File scripts\fetch-pdfium.ps1
# (or, in Git Bash: sh scripts/fetch-pdfium.sh)
```

### 3. Build and run

```powershell
# optimised build; the first build takes several minutes and downloads ONNX Runtime
cargo build --release -p pdftomd

# run it
cargo run --release -p pdftomd
# or open a PDF straight away
cargo run --release -p pdftomd -- "D:\path\to\file.pdf"
```

The executable is `target\release\pdftomd.exe`. It finds `pdfium.dll` in the checkout's `vendor\pdfium\bin`; to run it from another folder, copy `pdfium.dll` and `target\release\DirectML.dll` beside it, or use the package step below. PDFium is looked up in this order: `PDFTOMD_PDFIUM_DIR`, a `pdfium` folder beside the executable, the executable's folder, then `vendor\pdfium\bin` in the checkout.

The OCR models are downloaded by the app the first time a PDF needs them.

### 4. Optional: make an installer or a portable folder for your own use

`scripts/package.ps1` builds the release and puts everything needed into `dist\`. The installer is made with [Inno Setup 6](https://jrsoftware.org/isinfo.php) from `installer/pdf2md.iss`.

```powershell
# once: Inno Setup 6 (or set INNO_SETUP to the folder holding ISCC.exe)
winget install --id JRSoftware.InnoSetup -e

# installer and portable zip
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# portable zip only (no Inno Setup needed)
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipInstaller

# reuse the existing target\release build
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipBuild
```

| Output in `dist\` | What it is |
| --- | --- |
| `PDF2MD-<version>-setup.exe` | Installer: per-user (no admin rights) or all-users install, Start menu entry, optional desktop shortcut and "Convert with PDF2MD" in the PDF right-click menu, uninstaller |
| `PDF2MD-<version>-win-x64.zip` | Portable build: unzip anywhere and run `PDF2MD.exe` |
| `PDF2MD-<version>-win-x64\` | The same files unpacked: `PDF2MD.exe`, `pdfium.dll`, `DirectML.dll`, `README.txt`, `licenses\` |

The installer can also run unattended:

```bat
:: current user, no prompts, with the right-click menu entry
PDF2MD-0.2.1-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER /TASKS="pdfcontextmenu"

:: silent uninstall of a current-user install
"%LOCALAPPDATA%\Programs\PDF2MD\unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES
```

Uninstalling asks whether to also delete the downloaded models and settings (`%LOCALAPPDATA%\PDF2MD` and `%APPDATA%\PDF2MD`).

### Development

```sh
# tests (the model tests skip unless the models are in target/test-models)
export PDFTOMD_MODELS_DIR="$PWD/target/test-models"
cargo run -p pdftomd-ocr --example models -- download text layout math
cargo test --workspace

# convert from the command line with OCR, tables and formulas (writes the .md beside the PDF, replacing it)
cargo run --release -p pdftomd-ocr --example convert -- "D:\path\to\file.pdf" --pages 1-10 --ocr auto
# add --cpu to keep the models off the GPU
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for code style and the pull request process.

## Roadmap

1. Optional high-quality mode with a vision-language OCR model (PaddleOCR-VL).

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, tests, code style and the pull request process.

## License

PDF2MD is free and open source under the [MIT License](LICENSE): you may use, copy, modify and distribute it, including in commercial work, as long as the licence notice is kept.

Third-party components keep their own licences: PDFium (BSD-3-Clause and Apache-2.0), ONNX Runtime (MIT), GPUI and GPUI Kit (Apache-2.0), the PaddleOCR models (Apache-2.0) and pix2text-mfr (MIT).
