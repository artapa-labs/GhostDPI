# Builds bin\ghostdpi-engine.exe (MSVC x64 /W4 /sdl /guard:cf), runs its self-test, updates
# SHA-256 hashes in crates\ghostdpi-core\src\config.rs, runs Rust tests, and builds
# bin\GhostDPI.exe (pure CPU Slint v1.19+ with +crt-static, zero WebView2/PowerShell).
# Copyright (c) 2026 Artapa.
#
# -Define NAME -Out path.exe  builds a comparison copy of the C engine elsewhere (no hashes/UI).
# -EngineOnly                 builds and verifies the C engine only (skips Rust UI build).
param([switch]$NoTest, [switch]$EngineOnly, [string]$Define, [string]$Out)

$ErrorActionPreference = 'Stop'
$root   = Split-Path $PSScriptRoot -Parent
$src    = Join-Path $root 'engine'
$vendor = Join-Path $root 'vendor\windivert'
$bin    = Join-Path $root 'bin'
$build  = Join-Path $root 'build'
New-Item -ItemType Directory -Force -Path $build | Out-Null

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio C++ build tools not found.' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'

$sources = 'main.c engine.c tls.c dns.c hostlist.c selftest.c' -split ' ' | ForEach-Object { "`"$src\$_`"" }
$cflags  = '/nologo /O2 /W4 /MT /GS /guard:cf /sdl /DNDEBUG /utf-8'
$lflags  = '/DYNAMICBASE /NXCOMPAT /HIGHENTROPYVA /GUARD:CF /SUBSYSTEM:CONSOLE /OPT:REF /OPT:ICF'
$libs    = "`"$build\WinDivert.lib`" winhttp.lib advapi32.lib `"$build\version.res`""
$exe     = if ($Out) { $Out } else { Join-Path $bin 'ghostdpi-engine.exe' }
if ($Define) { $cflags += " /D$Define" }

$cmd = @(
    "call `"$vcvars`" >nul",
    "lib /nologo /def:`"$vendor\WinDivert.def`" /machine:x64 /out:`"$build\WinDivert.lib`" >nul",
    "rc /nologo /fo `"$build\version.res`" `"$src\version.rc`"",
    "cl $cflags /I`"$vendor`" /Fo`"$build\\`" /Fe`"$exe`" $($sources -join ' ') /link $lflags $libs"
) -join ' && '

# vcvars64.bat looks for vswhere.exe on PATH.
$env:PATH = "$(Split-Path $vswhere -Parent);$env:PATH"
$ErrorActionPreference = 'Continue'
& cmd.exe /d /c "$cmd 2>&1"
$code = $LASTEXITCODE
$ErrorActionPreference = 'Stop'
if ($code -ne 0) { throw "Engine build failed ($code)." }
Write-Host "Built $exe"
if ($Out) { return }

if (-not $NoTest) {
    & (Join-Path $bin 'ghostdpi-engine.exe') --self-test
    if ($LASTEXITCODE -ne 0) { throw 'Engine self-test failed.' }
}

# Record verified engine SHA-256 hashes in crates\ghostdpi-core\src\config.rs.
$coreCfg = Join-Path $root 'crates\ghostdpi-core\src\config.rs'
if (Test-Path $coreCfg) {
    $entries = foreach ($f in 'ghostdpi-engine.exe', 'WinDivert.dll', 'WinDivert64.sys') {
        $h = (Get-FileHash (Join-Path $bin $f) -Algorithm SHA256).Hash.ToLower()
        "    (`r`n        `"$f`",`r`n        `"$h`",`r`n    ),"
    }
    $text  = [IO.File]::ReadAllText($coreCfg)
    $block = "// BEGIN ENGINE HASHES`r`npub const ENGINE_FILES: &[(&str, &str)] = &[`r`n" + ($entries -join "`r`n") + "`r`n];`r`n// END ENGINE HASHES"
    $new   = [regex]::Replace($text, '(?s)// BEGIN ENGINE HASHES.*?// END ENGINE HASHES', { param($m) $block })
    if ($new -ne $text) {
        [IO.File]::WriteAllText($coreCfg, $new, (New-Object Text.UTF8Encoding $false))
        Write-Host 'Engine hashes updated in crates\ghostdpi-core\src\config.rs'
    }
}

if ($EngineOnly) { return }

Push-Location $root
try {
    if (-not $NoTest) {
        & cargo test --workspace
        if ($LASTEXITCODE -ne 0) { throw "Rust test suite failed ($LASTEXITCODE)." }
    }
    & cargo build --release -p ghostdpi-ui
    if ($LASTEXITCODE -ne 0) { throw "Desktop UI release build failed ($LASTEXITCODE)." }
    Copy-Item -LiteralPath (Join-Path $root 'target\release\GhostDPI.exe') -Destination (Join-Path $bin 'GhostDPI.exe') -Force
    Write-Host ("Built " + (Join-Path $bin 'GhostDPI.exe'))
} finally {
    Pop-Location
}
