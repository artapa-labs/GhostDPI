<#
.SYNOPSIS
    Aligns (16 KB page-size compliant) and signs the GhostDPI Android release APK interactively.
.DESCRIPTION
    Never stores keystore passwords in files or environment variables; apksigner prompts you
    directly in your own terminal window. Outputs dist\GhostDPI-Android-<Version>.apk and .sha256.
#>
[CmdletBinding()]
param(
    [string]$Version = "2.0.0",
    [string]$Keystore = "$env:USERPROFILE\Documents\Projects\GhostDPI-keys\ghostdpi-release.jks",
    [string]$KeyAlias = "ghostdpi"
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$SdkDir = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
$BuildTools = Join-Path $SdkDir "build-tools\36.0.0"
$ZipAlign = Join-Path $BuildTools "zipalign.exe"
$ApkSigner = Join-Path $BuildTools "apksigner.bat"

$JdkDir = if ($env:JAVA_HOME) {
    $env:JAVA_HOME
} else {
    $found = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Programs\Temurin-21") -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { $found.FullName } else { "" }
}
if ($JdkDir) {
    $env:JAVA_HOME = $JdkDir
    $env:PATH = "$JdkDir\bin;$env:PATH"
}

$UnsignedApk = Join-Path $RepoRoot "android\app\build\outputs\apk\release\app-release-unsigned.apk"
if (-not (Test-Path $UnsignedApk)) { throw "Unsigned release APK not found at $UnsignedApk. Run scripts\build-android.ps1 -BuildType release first." }
if (-not (Test-Path $Keystore)) { throw "Keystore not found at $Keystore" }
if (-not (Test-Path $ZipAlign)) { throw "zipalign.exe not found at $ZipAlign" }
if (-not (Test-Path $ApkSigner)) { throw "apksigner.bat not found at $ApkSigner" }

$DistDir = Join-Path $RepoRoot "dist"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$AlignedApk = Join-Path $RepoRoot "build\GhostDPI-Android-$Version-aligned.apk"
$SignedApk = Join-Path $DistDir "GhostDPI-Android-$Version.apk"
$ShaFile = "$SignedApk.sha256"

Write-Host "[1/3] Running zipalign (16 KB page-size compliant)..." -ForegroundColor Cyan
& $ZipAlign -P 16 -f -v 4 $UnsignedApk $AlignedApk | Out-Null
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[2/3] Signing APK interactively with apksigner (v2 + v3)..." -ForegroundColor Cyan
& $ApkSigner sign --ks $Keystore --ks-key-alias $KeyAlias --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --out $SignedApk $AlignedApk
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[3/3] Verifying signature and writing SHA-256..." -ForegroundColor Cyan
& $ApkSigner verify --print-certs $SignedApk
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$hash = (Get-FileHash $SignedApk -Algorithm SHA256).Hash.ToLower()
$line = "$hash  GhostDPI-Android-$Version.apk`r`n"
[System.IO.File]::WriteAllText($ShaFile, $line, [System.Text.UTF8Encoding]::new($false))
Remove-Item $AlignedApk -Force -ErrorAction SilentlyContinue

Write-Host ""
Write-Host "Signed APK: $SignedApk ($((Get-Item $SignedApk).Length) bytes)" -ForegroundColor Green
Write-Host "SHA-256:    $hash" -ForegroundColor Green
