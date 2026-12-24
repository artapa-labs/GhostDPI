# Packages a verified, ready-to-share GhostDPI release ZIP, the Inno Setup 7 installer
# (scripts\setup.iss) and their SHA-256 files in dist\.
# Refuses to package if any binary in bin\ fails SHA-256 verification or imports WebView2/CRT DLLs.
# Copyright (c) 2026 Artapa. MIT License (LICENSE).
[CmdletBinding()]
param([switch]$Rebuild)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'dist'
$libRs = Join-Path $root 'crates\ghostdpi-core\src\lib.rs'
$cfgRs = Join-Path $root 'crates\ghostdpi-core\src\config.rs'
$commonH = Join-Path $root 'engine\common.h'

if ($Rebuild) {
    & (Join-Path $PSScriptRoot 'build.ps1')
    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
}

$libText = [IO.File]::ReadAllText($libRs)
if ($libText -notmatch 'pub const APP_VERSION:\s*&str\s*=\s*"([^"]+)"') {
    throw 'Could not read APP_VERSION from crates\ghostdpi-core\src\lib.rs.'
}
$version = $Matches[1]

$commonText = [IO.File]::ReadAllText($commonH)
if ($commonText -notmatch 'GHOSTDPI_VERSION\s+"([^"]+)"' -or $Matches[1] -ne $version) {
    throw "engine\common.h version ($($Matches[1])) does not match APP_VERSION ($version)."
}

# Parse recorded SHA-256 hashes from crates\ghostdpi-core\src\config.rs and verify bin\.
$cfgText = [IO.File]::ReadAllText($cfgRs)
if ($cfgText -notmatch '(?s)// BEGIN ENGINE HASHES(.*?)// END ENGINE HASHES') {
    throw 'Could not find ENGINE HASHES block in crates\ghostdpi-core\src\config.rs.'
}
$hashBlock = $Matches[1]
$expected = [ordered]@{}
foreach ($m in [regex]::Matches($hashBlock, '"([^"]+)"\s*,\s*"([0-9a-fA-F]{64})"')) {
    $expected[$m.Groups[1].Value] = $m.Groups[2].Value.ToLower()
}
if ($expected.Count -lt 3) { throw 'Incomplete ENGINE HASHES block in crates\ghostdpi-core\src\config.rs.' }

$binDir = Join-Path $root 'bin'
foreach ($f in $expected.Keys) {
    $p = Join-Path $binDir $f
    if (-not (Test-Path -LiteralPath $p)) { throw "Missing binary: $p" }
    $actual = (Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash.ToLower()
    if ($actual -ne $expected[$f]) {
        throw "SHA-256 mismatch for $f (expected $($expected[$f]), got $actual). Run scripts\build.ps1 first."
    }
}

$guiExe = Join-Path $binDir 'GhostDPI.exe'
if (-not (Test-Path -LiteralPath $guiExe)) {
    throw "Missing $guiExe. Run scripts\build.ps1 first."
}

# Audit GhostDPI.exe DLL imports: must never depend on WebView2, Edge, VCRUNTIME, or GPU drivers.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path -LiteralPath $vswhere) {
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if ($vs) {
        $db = Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC') -Recurse -Filter 'dumpbin.exe' |
              Where-Object { $_.FullName -match 'Hostx64\\x64' } | Select-Object -First 1
        if ($db) {
            $deps = & $db.FullName /nologo /dependents $guiExe
            $bad = $deps | Select-String -Pattern 'WebView2|VCRUNTIME|MSVCP|d3d12|vulkan|opengl32|dxgi|skia'
            if ($bad) { throw "Forbidden DLL dependency detected in GhostDPI.exe: $($bad -join ', ')" }
        }
    }
}

# Verify setup.iss keeps UTF-8 BOM (needed for Turkish messages in Inno Setup).
$issBytes = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'setup.iss'))
if ($issBytes.Length -lt 3 -or $issBytes[0] -ne 0xEF -or $issBytes[1] -ne 0xBB -or $issBytes[2] -ne 0xBF) {
    throw 'scripts\setup.iss is missing its UTF-8 BOM.'
}

$shipMap = [ordered]@{
    'bin\GhostDPI.exe'              = 'GhostDPI.exe'
    'bin\ghostdpi-engine.exe'       = 'bin\ghostdpi-engine.exe'
    'bin\WinDivert.dll'             = 'bin\WinDivert.dll'
    'bin\WinDivert64.sys'           = 'bin\WinDivert64.sys'
    'README.md'                     = 'README.md'
    'LICENSE'                       = 'LICENSE'
    'licenses\LICENSE-windivert.txt' = 'licenses\LICENSE-windivert.txt'
    'licenses\LICENSE-onest.txt'    = 'licenses\LICENSE-onest.txt'
    'licenses\LICENSE-gpl-3.0.txt'  = 'licenses\LICENSE-gpl-3.0.txt'
}
foreach ($rel in $shipMap.Keys) {
    if (-not (Test-Path -LiteralPath (Join-Path $root $rel))) {
        throw "Missing required release file: $rel"
    }
}

New-Item -ItemType Directory -Path $dist -Force | Out-Null
$zipName = "GhostDPI-$version-win64.zip"
$zipPath = Join-Path $dist $zipName
$shaPath = "$zipPath.sha256"
$stage   = Join-Path ([IO.Path]::GetTempPath()) ("ghostdpi-pkg-" + [Guid]::NewGuid().ToString('N'))

try {
    $inner = Join-Path $stage 'GhostDPI'
    foreach ($srcRel in $shipMap.Keys) {
        $dst = Join-Path $inner $shipMap[$srcRel]
        $dstDir = Split-Path -Parent $dst
        if (-not (Test-Path -LiteralPath $dstDir)) { New-Item -ItemType Directory -Path $dstDir -Force | Out-Null }
        Copy-Item -LiteralPath (Join-Path $root $srcRel) -Destination $dst -Force
    }
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [System.IO.Compression.ZipFile]::CreateFromDirectory(
        $stage, $zipPath, [System.IO.Compression.CompressionLevel]::Optimal, $false
    )
} finally {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}

$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText($shaPath, "$zipHash  $zipName`r`n", (New-Object Text.UTF8Encoding $false))
$sizeMb = [Math]::Round((Get-Item -LiteralPath $zipPath).Length / 1MB, 2)

Write-Host "Packaged $zipPath ($sizeMb MB)"
Write-Host "SHA-256  $zipHash"

# Compile Inno Setup 7 installer (zero PowerShell; upgrades v1.x in place preserving state.json).
$iscc = Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe'
if (-not (Test-Path -LiteralPath $iscc)) { throw 'Inno Setup 7 (ISCC.exe) not found; install it to build the setup.' }
& $iscc /Q "/DAppVersion=$version" "/O$dist" (Join-Path $PSScriptRoot 'setup.iss')
if ($LASTEXITCODE -ne 0) { throw "Setup build failed ($LASTEXITCODE)." }
$setupName = "GhostDPI-Setup-$version.exe"
$setupPath = Join-Path $dist $setupName
$setupHash = (Get-FileHash -LiteralPath $setupPath -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$setupPath.sha256", "$setupHash  $setupName`r`n", (New-Object Text.UTF8Encoding $false))
Write-Host "Packaged $setupPath ($([Math]::Round((Get-Item -LiteralPath $setupPath).Length / 1MB, 2)) MB)"
Write-Host "SHA-256  $setupHash"
