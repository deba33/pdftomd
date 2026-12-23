# Builds a release of PDF2MD and packs it into dist\PDF2MD-<version>-win-x64.zip.
# Usage (from the repository root):  pwsh scripts\package.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$pdfium = Join-Path $root "vendor\pdfium\bin\pdfium.dll"
if (-not (Test-Path $pdfium)) {
    throw "PDFium is missing. Run 'sh scripts/fetch-pdfium.sh' first."
}

cargo build --release -p pdftomd
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$version = (Select-String -Path "Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name = "PDF2MD-$version-win-x64"
$stage = Join-Path $root "dist\$name"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

$release = Join-Path $root "target\release"
Copy-Item (Join-Path $release "pdftomd.exe") (Join-Path $stage "PDF2MD.exe")
Copy-Item $pdfium $stage
# ONNX Runtime is linked statically; its DirectML provider ships as a DLL.
$directml = Join-Path $release "DirectML.dll"
if (Test-Path $directml) { Copy-Item $directml $stage }

$licenses = Join-Path $stage "licenses"
New-Item -ItemType Directory -Force $licenses | Out-Null
Copy-Item (Join-Path $root "vendor\pdfium\LICENSE") (Join-Path $licenses "PDFium-LICENSE.txt")
@"
PDF2MD $version

Run PDF2MD.exe. OCR models are downloaded on first use into
%LOCALAPPDATA%\PDF2MD\models:
  - PP-OCRv6 small (PaddlePaddle, Apache-2.0)
  - PP-DocLayout_plus-L and SLANet_plus (PaddlePaddle, Apache-2.0), optional
  - pix2text-mfr 1.5 (breezedeus, MIT), optional
"@ | Set-Content (Join-Path $stage "README.txt") -Encoding UTF8

$zip = Join-Path $root "dist\$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Write-Host "Packaged $zip"
