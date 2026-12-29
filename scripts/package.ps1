# Builds a release of PDF2MD and packs it as:
#   dist\PDF2MD-<version>-setup.exe     Windows installer (needs Inno Setup 6)
#   dist\PDF2MD-<version>-win-x64.zip   portable zip
#
# Usage (from the repository root):
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1                 # installer and zip
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipInstaller  # zip only
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipBuild      # reuse target\release
#
# Inno Setup is found on PATH, in its default install folders, or through the
# INNO_SETUP environment variable (the folder containing ISCC.exe).
param(
    [switch]$SkipInstaller,
    [switch]$SkipBuild
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$pdfium = Join-Path $root "vendor\pdfium\bin\pdfium.dll"
if (-not (Test-Path $pdfium)) {
    throw "PDFium is missing. Run 'powershell -ExecutionPolicy Bypass -File scripts\fetch-pdfium.ps1' first."
}

if (-not $SkipBuild) {
    cargo build --release -p pdftomd
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}

$version = (Select-String -Path "Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name = "PDF2MD-$version-win-x64"
$dist = Join-Path $root "dist"
$stage = Join-Path $dist $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

# Stage the files both packages ship.
$release = Join-Path $root "target\release"
Copy-Item (Join-Path $release "pdftomd.exe") (Join-Path $stage "PDF2MD.exe")
Copy-Item $pdfium $stage
# ONNX Runtime is linked statically; its DirectML (GPU) provider ships as a DLL.
$directml = Join-Path $release "DirectML.dll"
if (Test-Path $directml) { Copy-Item $directml $stage }

$licenses = Join-Path $stage "licenses"
New-Item -ItemType Directory -Force $licenses | Out-Null
Copy-Item (Join-Path $root "LICENSE") (Join-Path $licenses "PDF2MD-LICENSE.txt")
Copy-Item (Join-Path $root "vendor\pdfium\LICENSE") (Join-Path $licenses "PDFium-LICENSE.txt")
@"
PDF2MD $version

Converts PDF documents into Markdown on this computer.

OCR models are downloaded on first use into %LOCALAPPDATA%\PDF2MD\models:
  - PP-OCRv6 small (PaddlePaddle, Apache-2.0)
  - PP-DocLayout_plus-L and SLANet_plus (PaddlePaddle, Apache-2.0), optional
  - pix2text-mfr 1.5 (breezedeus, MIT), optional
  - PP-OCRv5 language models (PaddlePaddle, Apache-2.0), optional
  - Tesseract tessdata_best models (Apache-2.0), optional, read with tesseroxide

With a DirectX 12 GPU the models run on it through DirectML; otherwise on the CPU.

Source code and issues: https://github.com/deba33/pdftomd
"@ | Set-Content (Join-Path $stage "README.txt") -Encoding UTF8

# Portable zip.
$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Write-Host "Packaged $zip"

if ($SkipInstaller) { return }

# Installer.
function Find-Iscc {
    $candidates = @()
    if ($env:INNO_SETUP) { $candidates += Join-Path $env:INNO_SETUP "ISCC.exe" }
    $onPath = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($onPath) { $candidates += $onPath.Source }
    $candidates += @(
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
        (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
        (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe")
    )
    $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}

$iscc = Find-Iscc
if (-not $iscc) {
    throw "Inno Setup 6 was not found. Install it with 'winget install JRSoftware.InnoSetup' or run with -SkipInstaller."
}
& $iscc /Q "/DAppVersion=$version" "/DSourceDir=$stage" "/DOutputDir=$dist" (Join-Path $root "installer\pdf2md.iss")
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }
Write-Host "Packaged $(Join-Path $dist "PDF2MD-$version-setup.exe")"
