# Downloads the PDFium build that matches pdfium-render's `pdfium_8179` feature
# into vendor\pdfium. Run once after cloning (from the repository root):
#   powershell -ExecutionPolicy Bypass -File scripts\fetch-pdfium.ps1
$ErrorActionPreference = "Stop"
$version = "8179"
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root "vendor\pdfium"
$url = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$version/pdfium-win-x64.tgz"

New-Item -ItemType Directory -Force $dest | Out-Null
$archive = Join-Path $dest "pdfium.tgz"
# Windows' own curl.exe and tar.exe (Windows 10 1803 and later); other tar
# builds on PATH, such as Git's, can misread "D:\" as a remote host.
$curl = Join-Path $env:SystemRoot "System32\curl.exe"
$tar = Join-Path $env:SystemRoot "System32\tar.exe"
& $curl -fsSL $url -o $archive
if ($LASTEXITCODE -ne 0) { throw "Downloading PDFium failed" }
& $tar -xzf $archive -C $dest
if ($LASTEXITCODE -ne 0) { throw "Extracting PDFium failed" }
Remove-Item $archive
Write-Host "PDFium chromium/$version installed in $dest"
