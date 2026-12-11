param(
  # Partner Center > Product management > Product identity.
  [string]$IdentityName = "20715EerieGoesD.FormatReaper",
  [string]$Publisher = "CN=A2A89A47-0B2B-4C32-B85C-9753888A9FFC",
  [string]$Version = "1.0.2.0",
  [ValidateSet("x64", "x86", "arm64")]
  [string]$Architecture = "x64"
)

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$Root = Split-Path -Parent $ScriptDir

# makeappx/makepri are host tools (makepri has no ARM build), so always look
# them up under x64 whatever we are packaging for.
$ToolArch = "x64"

# A cross-compiled build lands in target\<rust-target>\release, not target\release.
$RustTarget = switch ($Architecture) {
  "arm64" { "aarch64-pc-windows-msvc" }
  "x86"   { "i686-pc-windows-msvc" }
  default { "" }
}
$ReleaseDir = if ($RustTarget) {
  Join-Path $Root "src-tauri\target\$RustTarget\release"
} else {
  Join-Path $Root "src-tauri\target\release"
}
$Template = Join-Path $Root "packaging\msix\AppxManifest.xml.template"
$AssetsSrc = Join-Path $Root "packaging\msix\assets"
$DistRoot = Join-Path $Root "msix-dist"
$LayoutDir = Join-Path $DistRoot "layout"
$AssetsDir = Join-Path $LayoutDir "Assets"
$PackagePath = Join-Path $DistRoot "FormatReaper_$($Version)_$($Architecture).msix"

function Find-WindowsKitTool {
  param([string]$ToolName)
  $kitsRoot = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
  if (-not (Test-Path $kitsRoot)) {
    throw "Windows Kits folder not found. Install the Windows SDK (MSIX packaging tools)."
  }
  $versions = Get-ChildItem -LiteralPath $kitsRoot -Directory | Sort-Object Name -Descending
  foreach ($version in $versions) {
    $candidate = Join-Path $version.FullName "$ToolArch\$ToolName"
    if (Test-Path $candidate) { return $candidate }
  }
  throw "$ToolName not found under $kitsRoot"
}

# Always build, so a stale exe is never packaged. The page (src/) is baked into
# the exe, and a change to it alone does not make Rust rebuild, so lib.rs is
# touched first.
$ExeName = "format-reaper.exe"
$ReleaseExe = Join-Path $ReleaseDir $ExeName
(Get-Item (Join-Path $Root "src-tauri\src\lib.rs")).LastWriteTime = Get-Date
Push-Location $Root
try {
  if ($RustTarget) { npx tauri build --no-bundle --target $RustTarget }
  else { npx tauri build --no-bundle }
  if ($LASTEXITCODE -ne 0) { throw "tauri build failed with exit code $LASTEXITCODE" }
} finally { Pop-Location }
if (-not (Test-Path $ReleaseExe)) {
  $exe = Get-ChildItem -LiteralPath $ReleaseDir -Filter *.exe -File |
    Where-Object { $_.Name -notlike "*setup*" } | Select-Object -First 1
  if (-not $exe) { throw "No release exe found in $ReleaseDir" }
  $ExeName = $exe.Name
  $ReleaseExe = $exe.FullName
}

# Stage the package layout: exe + Assets + manifest.
if (Test-Path $LayoutDir) { Remove-Item -LiteralPath $LayoutDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $AssetsDir | Out-Null
Copy-Item -LiteralPath $ReleaseExe -Destination (Join-Path $LayoutDir $ExeName) -Force
Copy-Item -Path (Join-Path $AssetsSrc "*.png") -Destination $AssetsDir -Force

# FFmpeg ships inside the app, in an "ffmpeg" folder next to the exe (the app
# puts it first on PATH at start). LGPL build, fetched by fetch-ffmpeg.ps1.
$FfmpegSrc = Join-Path $Root "vendor\ffmpeg\$Architecture"
if (-not (Test-Path (Join-Path $FfmpegSrc "ffmpeg.exe"))) { & (Join-Path $ScriptDir "fetch-ffmpeg.ps1") }
if (-not (Test-Path (Join-Path $FfmpegSrc "ffmpeg.exe"))) { throw "FFmpeg for $Architecture missing in $FfmpegSrc" }
$FfmpegDst = Join-Path $LayoutDir "ffmpeg"
New-Item -ItemType Directory -Force -Path $FfmpegDst | Out-Null
Copy-Item -Path (Join-Path $FfmpegSrc "*") -Destination $FfmpegDst -Force

$manifest = Get-Content -Raw -LiteralPath $Template
$manifest = $manifest.Replace("{{IDENTITY_NAME}}", $IdentityName)
$manifest = $manifest.Replace("{{PUBLISHER}}", $Publisher)
$manifest = $manifest.Replace("{{VERSION}}", $Version)
$manifest = $manifest.Replace("{{ARCHITECTURE}}", $Architecture)
$manifest = $manifest.Replace("{{EXE_NAME}}", $ExeName)
Set-Content -LiteralPath (Join-Path $LayoutDir "AppxManifest.xml") -Value $manifest -Encoding UTF8

# The target-based "unplated" taskbar icons are qualified resource names, so the
# package needs a resource index or Windows ignores them and plates the icon.
# The config file is written outside the layout so it never ends up packaged.
$makePri = Find-WindowsKitTool "makepri.exe"
$PriConfig = Join-Path $DistRoot "priconfig.xml"
if (Test-Path $PriConfig) { Remove-Item -LiteralPath $PriConfig -Force }
& $makePri createconfig /cf $PriConfig /dq en-US /o
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed with exit code $LASTEXITCODE" }
& $makePri new /pr $LayoutDir /cf $PriConfig /of (Join-Path $LayoutDir "resources.pri") /o
if ($LASTEXITCODE -ne 0) { throw "makepri new failed with exit code $LASTEXITCODE" }
Remove-Item -LiteralPath $PriConfig -Force -ErrorAction SilentlyContinue
if (-not (Test-Path (Join-Path $LayoutDir "resources.pri"))) { throw "resources.pri was not written into the layout" }

# Pack (unsigned; the Microsoft Store re-signs on submission).
New-Item -ItemType Directory -Force -Path $DistRoot | Out-Null
$makeAppx = Find-WindowsKitTool "makeappx.exe"
& $makeAppx pack /d $LayoutDir /p $PackagePath /o /v
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with exit code $LASTEXITCODE" }

Write-Host "MSIX created: $PackagePath"
