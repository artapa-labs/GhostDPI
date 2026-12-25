<#
.SYNOPSIS
    Builds GhostDPI Android native libraries (Rust + hev-socks5-tunnel) and APK.
.DESCRIPTION
    1. Runs host Rust tests for crates/ghostdpi-android.
    2. Cross-compiles libghostdpi_android.so for arm64-v8a, armeabi-v7a, x86_64 with 16 KB alignment.
    3. Builds MIT hev-socks5-tunnel (v2.21.0) via Android NDK bound to com/artapa/ghostdpi/vpn/TunnelBridge.
    4. Runs Android JUnit tests and builds debug or release APK via Gradle Wrapper.
#>
[CmdletBinding()]
param(
    [ValidateSet("debug", "release")]
    [string]$BuildType = "debug",
    [switch]$SkipNative
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

$SdkDir = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
$NdkDir = Join-Path $SdkDir "ndk\28.2.13676358"
$JdkDir = if ($env:JAVA_HOME) {
    $env:JAVA_HOME
} else {
    $found = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Programs\Temurin-21") -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found) { $found.FullName } else { "" }
}

if (-not (Test-Path $SdkDir)) { throw "Android SDK not found at $SdkDir" }
if (-not (Test-Path $NdkDir)) { throw "Android NDK 28.2.13676358 not found at $NdkDir" }
if (-not (Test-Path $JdkDir)) { throw "JDK 21 not found; set JAVA_HOME" }

$env:JAVA_HOME = $JdkDir
$env:ANDROID_HOME = $SdkDir
$env:ANDROID_SDK_ROOT = $SdkDir
$env:ANDROID_NDK_HOME = $NdkDir

$JniOut = Join-Path $RepoRoot "android\app\src\main\jniLibs"
New-Item -ItemType Directory -Force -Path $JniOut | Out-Null

if (-not $SkipNative) {
    Write-Host "[1/4] Running Rust unit & loopback tests..." -ForegroundColor Cyan
    cargo test --manifest-path (Join-Path $RepoRoot "crates\ghostdpi-android\Cargo.toml")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[2/4] Cross-compiling libghostdpi_android.so (arm64-v8a, armeabi-v7a, x86_64)..." -ForegroundColor Cyan
    $env:RUSTFLAGS = "-C link-arg=-Wl,-z,max-page-size=16384"
    cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -P 26 -o $JniOut build --release --manifest-path (Join-Path $RepoRoot "crates\ghostdpi-android\Cargo.toml")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[3/4] Building MIT hev-socks5-tunnel v2.21.0..." -ForegroundColor Cyan
    $HevDir = Join-Path $RepoRoot "build\hev-socks5-tunnel"
    if (-not (Test-Path $HevDir)) {
        git clone --depth 1 --branch 2.21.0 --recurse-submodules --shallow-submodules https://github.com/heiher/hev-socks5-tunnel.git $HevDir
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    $NdkBuild = Join-Path $NdkDir "ndk-build.cmd"
    & $NdkBuild -C $HevDir `
        "NDK_PROJECT_PATH=$HevDir" `
        "APP_BUILD_SCRIPT=$HevDir\Android.mk" `
        "NDK_APPLICATION_MK=$HevDir\Application.mk" `
        'APP_ABI=arm64-v8a armeabi-v7a x86_64' `
        'APP_PLATFORM=android-26' `
        'APP_CFLAGS=-DPKGNAME=com/artapa/ghostdpi/vpn -DCLSNAME=TunnelBridge' `
        "NDK_LIBS_OUT=$JniOut" `
        hev-socks5-tunnel -j8
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    foreach ($abi in @("arm64-v8a", "armeabi-v7a", "x86_64")) {
        $src = Join-Path $HevDir "obj\local\$abi\libhev-socks5-tunnel.so"
        $dst = Join-Path $JniOut "$abi\libhev-socks5-tunnel.so"
        if (-not (Test-Path $dst) -and (Test-Path $src)) {
            Copy-Item $src $dst -Force
        }
    }
}

Write-Host "[4/4] Running Gradle unit tests and assembling $BuildType APK..." -ForegroundColor Cyan
$LocalProps = Join-Path $RepoRoot "android\local.properties"
$EscSdk = $SdkDir.Replace('\', '\\')
Set-Content -Path $LocalProps -Value "sdk.dir=$EscSdk" -Encoding Ascii

Push-Location (Join-Path $RepoRoot "android")
try {
    $task = if ($BuildType -eq "release") { "assembleRelease" } else { "assembleDebug" }
    & .\gradlew.bat testDebugUnitTest $task --no-daemon
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

$ApkDir = Join-Path $RepoRoot "android\app\build\outputs\apk\$BuildType"
Get-ChildItem $ApkDir -Filter "*.apk" | Select-Object Name, Length, FullName
