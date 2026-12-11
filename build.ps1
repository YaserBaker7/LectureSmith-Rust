param(
    [switch]$TestOnly
)

$ErrorActionPreference = "Stop"

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$mingwBin = (Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Recurse -Filter "dlltool.exe" -ErrorAction SilentlyContinue | Select-Object -First 1).DirectoryName
if ($mingwBin) {
    $env:PATH = "$cargoBin;$mingwBin;$env:PATH"
} else {
    $env:PATH = "$cargoBin;$env:PATH"
}

# Use Windows 8.3 short path so GNU windres handles spaces in the project folder name cleanly
$shortRoot = (cmd /c "for %I in (""$PSScriptRoot"") do @echo %~sI").Trim()
$manifest = Join-Path $shortRoot "src-tauri\Cargo.toml"

if ($TestOnly) {
    cargo +stable-x86_64-pc-windows-gnu test --lib --manifest-path $manifest
    exit $LASTEXITCODE
}

Write-Host "1/3 Building frontend bundle..." -ForegroundColor Cyan
npm.cmd run build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "2/3 Building Rust release executable..." -ForegroundColor Cyan
cargo +stable-x86_64-pc-windows-gnu build --release --features custom-protocol --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "3/3 Staging standalone release folder..." -ForegroundColor Cyan
$releaseDir = Join-Path $PSScriptRoot "release"
New-Item -ItemType Directory -Force $releaseDir | Out-Null
Copy-Item (Join-Path $PSScriptRoot "src-tauri\target\release\lecturesmith.exe") (Join-Path $releaseDir "LectureSmith.exe") -Force
Copy-Item (Join-Path $PSScriptRoot "src-tauri\target\release\WebView2Loader.dll") (Join-Path $releaseDir "WebView2Loader.dll") -Force
Copy-Item (Join-Path $PSScriptRoot "src-tauri\resources\pdfium.dll") (Join-Path $releaseDir "pdfium.dll") -Force

Write-Host "4/4 Building single-file LectureSmithRust.exe..." -ForegroundColor Cyan
$launcherManifest = Join-Path $shortRoot "launcher\Cargo.toml"
cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path $launcherManifest
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Copy-Item (Join-Path $PSScriptRoot "launcher\target\release\LectureSmithRust.exe") (Join-Path $releaseDir "LectureSmithRust.exe") -Force

Write-Host "Done! Launch: $releaseDir\LectureSmithRust.exe" -ForegroundColor Green
