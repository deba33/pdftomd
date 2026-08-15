# Bundling Guide for PDF2MD

This document explains how to prepare the bundled runtimes required to build the Windows installer.

## Directory Structure

Before running `cargo tauri build`, the following directories must be populated under `src-tauri/`:

```
src-tauri/
├── sidecar/
│   └── converter.py          # Already present in the repo
├── python/
│   ├── python.exe            # Portable/embedded Python interpreter
│   ├── pythonXXX.dll         # Python runtime DLL
│   ├── Lib/
│   │   └── site-packages/
│   │       ├── opendataloader_pdf/  # Fast PDF parser
│   │       ├── docling/             # Local OCR/layout backend
│   │       ├── easyocr/             # English OCR engine
│   │       └── cv2/                 # Photo preprocessing
│   └── ...                   # Other standard library files
├── jre/
│   ├── bin/
│   │   └── java.exe          # Java runtime executable
│   ├── lib/
│   │   └── ...               # JRE libraries
│   └── ...                   # Other JRE files
└── tauri.conf.json
```

## Setup Instructions

### 1. Python Runtime (`python/`)

The application requires a 64-bit Python 3.13 embedded distribution with the locked PDF, OCR, and photo-preprocessing runtime. OpenDataLoader's “hybrid” extra refers to its local OCR backend; PDF2MD still publishes Markdown only.

**Steps:**

1. Download the [Python embeddable package](https://www.python.org/downloads/windows/) for Windows (64-bit, zip file).
2. Extract it into `src-tauri/python/`.
3. Enable pip in the embedded distribution:
   - Uncomment the `import site` line in `pythonXX._pth` file.
   - Download and run `get-pip.py` using the embedded Python.
4. Install the build backend required by one locked source package:
   ```powershell
   .\src-tauri\python\python.exe -m pip install --upgrade setuptools==84.0.0 wheel==0.48.0 --target .\src-tauri\python\Lib\site-packages
   ```
5. Install the tested Windows runtime lock:
   ```powershell
   .\src-tauri\python\python.exe -m pip install --upgrade -r .\src-tauri\requirements-runtime.lock.txt --target .\src-tauri\python\Lib\site-packages
   ```
6. Verify all native and server dependencies:
   ```powershell
   .\src-tauri\python\python.exe -c "import cv2, easyocr, fastapi, numpy, opendataloader_pdf, pymupdf, pypdf, torch, uvicorn; import opendataloader_pdf.hybrid_server as h; h._check_dependencies(); print('OCR runtime OK')"
   ```

The tested OCR-enabled Python directory is approximately 1.4 GB uncompressed before model weights. Do not use the base-only `pip install opendataloader_pdf` recipe; the application will retain fast conversion but OCR will fail with missing dependencies.

### 2. Java Runtime (`jre/`)

The `opendataloader-pdf` library requires a Java runtime (JRE) to function.

**Steps:**

1. Download a minimal JRE from [Eclipse Adoptium](https://adoptium.net/) (Temurin JRE 17+, Windows x64, zip).
2. Extract the JRE contents into `src-tauri/jre/` so that `src-tauri/jre/bin/java.exe` exists.
3. Verify it works:
   ```powershell
   .\src-tauri\jre\bin\java.exe -version
   ```

### 3. Converter Sidecar (`sidecar/`)

The `converter.py` script is already in the repository at `src-tauri/sidecar/converter.py`. No additional setup is needed.

## Building the Installer

Once the above directories are populated:

```powershell
npm run tauri build
```

This produces an NSIS installer (`.exe`) in `src-tauri/target/release/bundle/nsis/`.

## Installer Behavior

- **Install mode**: `currentUser` — installs to the user's AppData directory, does not require admin privileges beyond initial UAC authorization.
- **WebView**: The Edge WebView2 bootstrapper is embedded in the installer and silently installs if not already present.
- **Uninstall**: The installer registers with Windows Apps & Features, providing a standard uninstall entry.
- **Bundled resources**: The Python runtime, JRE, and converter script are all bundled inside the installed application directory.
- **OCR models**: Model weights are not bundled. They download on the first OCR conversion and remain in app-local data for later offline use.
- **Portable inference**: Docling Torch compilation is disabled so release builds do not require Visual Studio Build Tools (`cl.exe`) on an end-user machine.

## Runtime Path Resolution

At runtime, the application resolves bundled resources relative to the application's resource directory:

- **Python**: `<resource_dir>/python/python.exe`
- **JRE**: `<resource_dir>/jre/bin/java.exe`
- **Converter script**: `<resource_dir>/sidecar/converter.py`
- **OCR model cache**: `<app-local-data>/ocr-models/`

The Rust sidecar module (`src/sidecar.rs`) uses `tauri::App::path()` API to resolve these paths dynamically.

## Notes

- The `python/` and `jre/` directories are listed in `.gitignore` because they contain large binary distributions.
- These directories must be prepared on the build machine before running `cargo tauri build`.
- For CI/CD, download and extract these runtimes as a build preparation step.
- The dependency lock targets Windows x64 and Python 3.13. Regenerate and fully retest it before changing Python or native-package versions.
- The first OCR use needs internet access for English Docling/EasyOCR model weights. PDFs remain local; only public model files are downloaded.
