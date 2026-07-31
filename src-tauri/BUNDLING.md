# Bundling Guide for PDF Converter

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
│   │       └── opendataloader_pdf/  # Installed package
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

The application requires a portable/embedded Python distribution with `opendataloader_pdf` installed.

**Steps:**

1. Download the [Python embeddable package](https://www.python.org/downloads/windows/) for Windows (64-bit, zip file).
2. Extract it into `src-tauri/python/`.
3. Enable pip in the embedded distribution:
   - Uncomment the `import site` line in `pythonXX._pth` file.
   - Download and run `get-pip.py` using the embedded Python.
4. Install the required package:
   ```powershell
   .\src-tauri\python\python.exe -m pip install opendataloader_pdf --target .\src-tauri\python\Lib\site-packages
   ```
5. Verify it works:
   ```powershell
   .\src-tauri\python\python.exe -c "import opendataloader_pdf; print('OK')"
   ```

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

## Runtime Path Resolution

At runtime, the application resolves bundled resources relative to the application's resource directory:

- **Python**: `<resource_dir>/python/python.exe`
- **JRE**: `<resource_dir>/jre/bin/java.exe`
- **Converter script**: `<resource_dir>/sidecar/converter.py`

The Rust sidecar module (`src/sidecar.rs`) uses `tauri::App::path()` API to resolve these paths dynamically.

## Notes

- The `python/` and `jre/` directories are listed in `.gitignore` since they contain large binary distributions (~100-300 MB combined).
- These directories must be prepared on the build machine before running `cargo tauri build`.
- For CI/CD, download and extract these runtimes as a build preparation step.
