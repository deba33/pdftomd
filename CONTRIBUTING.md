# Contributing to PDF2MD

Thanks for helping. Bug reports, test PDFs that convert badly, fixes and new features are all welcome.

## Reporting a problem

Open an issue with:

- what you did and what you expected;
- the PDF if you can share it, or a description (digital or scanned, columns, tables, formulas, language);
- the page numbers that convert badly and the Markdown you got;
- the lines from the app's **Log** panel;
- your Windows version and, for OCR problems, the GPU shown in the status bar.

Please remove anything private from PDFs before attaching them.

## Development setup

Requirements: Windows 10 or 11, [Rust](https://rustup.rs) 1.92 or newer, and Visual Studio 2022 Build Tools with the **Desktop development with C++** workload.

```sh
git clone <your fork>
cd pdftomd
powershell -ExecutionPolicy Bypass -File scripts\fetch-pdfium.ps1   # PDFium into vendor\ (or: sh scripts/fetch-pdfium.sh)
cargo run -p pdftomd            # runs the app
```

ONNX Runtime is downloaded by the `ort` crate during the first build.

### Repository layout

| Path | What it holds |
| --- | --- |
| `crates/pdftomd-core` | PDF reading, layout analysis, Markdown output. No UI and no machine learning. |
| `crates/pdftomd-ocr` | Model catalogue, downloads and ONNX inference (text, layout, tables, formulas), CPU or GPU. |
| `crates/pdftomd-app` | The GPUI desktop app. |
| `assets/` | Icons. |
| `scripts/` | PDFium download and release packaging. |
| `installer/` | Inno Setup script for the Windows installer (built by `scripts/package.ps1`). |

The UI design is kept in a FigCraft file outside version control; match the existing colours (`crates/pdftomd-app/src/theme.rs`) and components (`ui.rs`) when changing the UI.

## Tests

```sh
cargo test --workspace
```

The tests in `crates/pdftomd-ocr/tests/models.rs` run the real models and are skipped unless the models are present. To run them:

```sh
export PDFTOMD_MODELS_DIR="$PWD/target/test-models"
cargo run -p pdftomd-ocr --example models -- download text layout math
cargo test --workspace
```

On a machine with a DirectX 12 GPU, `gpu_and_cpu_read_the_same_text` also checks that GPU and CPU results agree.

Add a test with every fix or feature. Conversion rules (reading order, headings, lists, tables) are tested with small hand-made inputs in the module they belong to; anything that needs a real PDF can build one with PDFium, as `tests/models.rs` does.

To try a conversion without the UI:

```sh
cargo run --release -p pdftomd-ocr --example convert -- path/to/file.pdf --pages 1-5
```

## Code style

- Format with `cargo fmt` (the settings are in `rustfmt.toml`).
- Keep `cargo clippy --workspace --all-targets` free of warnings.
- Prefer small functions with a doc comment that says what they are for. Comments explain *why*, not *what*.
- Keep `pdftomd-core` free of UI and model code; it talks to OCR only through the `PageAnalyzer` trait.
- New models must be pinned to an exact revision with their size and SHA-256 in `crates/pdftomd-ocr/src/catalog.rs`, and their licence must allow redistribution and commercial use (Apache-2.0, MIT, BSD or similar).

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Make your change with tests, then run `cargo fmt`, `cargo clippy --workspace --all-targets` and `cargo test --workspace`.
3. Write commit messages in the imperative mood, e.g. `fix: keep table footers out of the last row`.
4. Open a pull request that describes the change, why it is needed and how you tested it. Include before/after Markdown for conversion changes and screenshots for UI changes.

## Licence

PDF2MD is released under the [MIT License](LICENSE). By contributing, you agree that your contributions are licensed under the same terms.
