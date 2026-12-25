<img src="assets/logo-256.png" width="96" align="right" alt="GhostDPI logo">

# GhostDPI

GhostDPI opens websites blocked by your internet provider's DPI (Deep Packet Inspection) or DNS
filters. It is not a VPN: your traffic goes straight to the destination server, so speed and ping
stay unchanged.

GhostDPI v2.0 ships as a native Rust + Slint desktop application (`GhostDPI.exe`, pure CPU software
renderer) with **zero PowerShell**, **zero WebView2 / Microsoft Edge**, and **zero GPU driver
dependencies**. Opening the interface takes ~50 ms at ~7 MB private RAM; closing the window drops
UI memory to **0 MB** while the C11 background engine stays running at ~5–10 MB RAM and ~0% CPU.

© 2026 Artapa. Source code (`engine/`, `crates/ghostdpi-core/`, `crates/ghostdpi-android/`,
`android/`) is licensed under the **MIT License** (`LICENSE`). Compiled Windows `GhostDPI.exe` GUI
binaries are distributed under **GNU GPLv3** (`licenses/LICENSE-gpl-3.0.txt`) alongside the
[WinDivert](https://github.com/basil00/WinDivert) packet driver (**LGPL-3.0**,
`licenses/LICENSE-windivert.txt`), [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel)
(**MIT**, `licenses/LICENSE-hev-socks5-tunnel.txt`), and the
[Onest](https://github.com/simpals/onest) typeface (**SIL OFL 1.1**, `licenses/LICENSE-onest.txt`).

## Requirements
- Windows 10 or 11 (64-bit), including stripped builds with Edge/WebView2 removed (AtlasOS, ReviOS,
  Windows 10 LTSC), with an administrator account.
- Kaspersky's HTTPS scanning can conflict with the WinDivert packet driver; disable encrypted
  connection scanning or remove Kaspersky if sites fail to open.

## Quick start

### Setup program (recommended)
1. Download `GhostDPI-Setup-<version>.exe` from the
   [latest release](https://github.com/artapa-labs/GhostDPI/releases/latest) and run it.
2. Optionally tick **Create a desktop shortcut**, then finish the wizard. GhostDPI installs to
   `C:\Program Files\GhostDPI` with Start Menu shortcuts and an entry in Windows' installed apps.
3. On first install, leave **Open GhostDPI to measure and install the service** ticked: the 4-step
   guided wizard explains what GhostDPI changes, lets you pick a DNS goal, measures your line
   automatically, and starts the background service. Once finished, close the window.
4. Upgrading from GhostDPI v1.x preserves your saved settings (`state.json` and site lists),
   removes legacy PowerShell launchers, and restarts the service automatically.

**Updates:** click **Check Updates** in the bottom-left sidebar (or under **Diagnostics & Advanced ->
Check Updates**). When a newer release exists, GhostDPI downloads `GhostDPI-Setup-<version>.exe`,
checks its SHA-256 against the release `.sha256` file over HTTPS, and installs it silently with your
settings kept.

To remove GhostDPI completely, use Windows' installed apps or **Diagnostics & Advanced -> Uninstall
GhostDPI**.

### Portable ZIP (no setup program)
Extract `GhostDPI-<version>-win64.zip` and double-click `GhostDPI.exe`.
- Run **Setup / Repair Wizard** to install the automatic background service, or
- Open **Diagnostics & Advanced -> Temp Mode & Log -> Run Temporarily** to run the engine without
  installing a service (closing the window or clicking **Stop Temp Mode** stops DPI bypass at once).
- Launch `GhostDPI.exe --tray` (or click **Launch System Tray**) for an optional unelevated status
  icon next to the Windows clock.

## Language
GhostDPI defaults to **English**, automatically switches to **Turkish** on Turkish Windows, and
can be switched anytime under **Diagnostics & Advanced -> Interface Language** (or via
`GhostDPI.exe --lang en` / `--lang tr`).

## Desktop interface

| View | What it does |
|---|---|
| **Overview** | Live protection status, active strategy, active DNS, background engine memory/CPU, one-click **Install / Repair (Auto)**, **Start / Stop**, quick site tester, and mobile guide link. |
| **Setup / Repair Wizard** | Beginner-first 4-step setup: explicit consent (D2), plain-language DNS goal picker (Auto Speed Test, Ad-Free AdGuard, Privacy Quad9, Family Safe, or Off), silent automatic strategy & TTL measurement, and hosts-pin verification. |
| **DNS Center (23)** | 23 verified encrypted DNS-over-HTTPS (DoH) providers grouped by Speed, Privacy, Ad Block, Security, and Family Safe, with live search, sorting (**Fastest**, **Default**, **A–Z**), a 1-click **Race All 23** live benchmark (DoH ms + local CDN RTT), and **Custom DoH URL** (NextDNS, Control D, AdGuard Private, or self-hosted) with optional IPv4 bootstrap. |
| **Site Test & Lists** | Instant domain tester diagnosing DNS blocks, DPI/SNI resets, TLS timeouts, certificate interception, IP blocks, or hosts-file pins; domain Exclude/Include editor with an optional one-click banking & government exclusion pack. |
| **Diagnostics & Advanced** | Three focused sub-tabs: **Diagnostics & System** (ping, DNS/DoH, Windows DoH bypass repair, hosts pins, conflicting DPI tools, TCP Auto-Tuning/RSS, anonymized clipboard report, language, tray, updates, uninstall), **Engine & DPI (v2.0)** (10 strategies plus `--fake-md5sig`, `--split-multi`, `--http-hostcase`, custom `--fake-sni`, TTL, and QUIC toggles), and **Temp Mode & Log** (embedded temporary engine with live feed and searchable/copyable 32 KB log). |

All probes open a verified Windows **Schannel** TLS handshake and close immediately without
requesting a page or launching a browser.

## How it works
- **No block, no changes:** automatic measuring tests **Direct (Encrypted DNS Only)** first. If
  every probe opens that way, GhostDPI leaves HTTPS, HTTP, and QUIC connections untouched and only
  answers DNS over HTTPS.
- **DPI blocks (C11 engine v2.0):** splits the opening TLS ClientHello or HTTP request into 2 or 3
  out-of-order segments (`--split`, `--split-sni`, `--split-multi`, 0 TCP sequence drift),
  optionally preceded by decoys the server discards (`--fake-badsum`, `--fake-badseq`,
  `--fake-md5sig` RFC 2385 TCP MD5 option, `--fake-ttl` capped below the server's hop distance read
  from its SYN-ACK, customizable `--fake-sni`), plus `--http-hostcase` for legacy HTTP filters.
- **Long ClientHellos:** modern browsers send post-quantum ClientHellos larger than one TCP
  segment, often placing the hostname in segment 2. With `--split-sni`, `--split-multi`, or site
  lists, the engine tracks the continuation segment so the hostname is still split or matched.
- **DNS blocks:** answers public UDP port 53 lookups over persistent HTTP/2 DNS-over-HTTPS
  (RFC 8484) with TTL caching, in-flight query coalescing, `HTTPS` (type 65 / ECH) record support,
  15 direct IP-certificate providers (zero bootstrap lookup), 8 hostname providers with loop-free
  in-memory bootstrap resolution, and custom `--dns-url` + `--dns-bootstrap`. Local LAN names and
  Tailscale MagicDNS stay on the local resolver.
- **QUIC:** drops only QUIC v1/v2 Initial packets (UDP 443, RFC 9000/9369 Long Header >= 1200 B)
  inside the kernel driver while TLS desync is active; disabled automatically in Direct mode.
- **Safety & integrity:** installs into administrator-only `C:\Program Files\GhostDPI` and verifies
  SHA-256 fingerprints of `ghostdpi-engine.exe`, `WinDivert.dll`, and `WinDivert64.sys` before
  every copy, service start, and temporary run.

## Privacy
GhostDPI collects zero telemetry, creates no accounts, and routes no traffic through VPN servers.
It connects only to:
- your chosen encrypted DNS provider while DNS protection is enabled (custom DoH URL paths are
  never written to logs or diagnostics reports);
- probe targets during Setup, Diagnostics, and Site Test (`1.1.1.1`, `8.8.8.8`, and test hosts for
  a verified TLS handshake that closes immediately);
- GitHub, only when you click **Check Updates**.

## If Windows or your antivirus warns you
GhostDPI's binaries are not code-signed yet. Windows SmartScreen may show "Windows protected your
PC", an antivirus may flag a new release by mistake, and Windows 11 Smart App Control may block
unsigned binaries.
- Download GhostDPI only from this repository's Releases page.
- Verify the SHA-256 of your download against the `.sha256` file beside it:
  `Get-FileHash .\GhostDPI-Setup-<version>.exe`
- Do not disable Microsoft Defender or Smart App Control, and do not add exclusions. Report a false
  positive at https://www.microsoft.com/wdsi/filesubmission and open an issue here.

## Mobile (Android & iOS)
- **Android (native app, Android 8.0+ / API 26+):** Native Kotlin + Jetpack Compose app paired with
  an isolated `:vpn` background `VpnService` (`crates/ghostdpi-android/` Rust core + MIT
  `hev-socks5-tunnel` TUN layer). Runs completely locally with no remote VPN server, drops UI
  memory to **0 MB** when swiped closed, includes all 23 verified DoH providers + Custom DoH + live
  Speed Race, per-app split tunneling, Quick Settings tile, Android Private DNS conflict detection,
  and a background survival guide. Distributed free via GitHub Releases (`android-v*` tags) and
  Obtainium.
- **iOS (iPhone / iPad):** Local zero-server profiles (`sing-box` local `tls_fragment` + zero-app
  Apple `.mobileconfig` encrypted DNS) are generated on
  [ghostdpi.artapa.com/#iphone](https://ghostdpi.artapa.com/#iphone).

## Folder layout

```
GhostDPI/
├── android/               # Native Kotlin + Jetpack Compose Android app (isolated :vpn process)
├── bin/                   # Compiled Windows GhostDPI.exe, ghostdpi-engine.exe, and signed WinDivert driver
├── crates/
│   ├── ghostdpi-core/     # MIT Rust core: state, DNS catalog, Schannel probes, SCM, diagnostics, updater
│   ├── ghostdpi-ui/       # GPLv3 Slint v1.19+ pure-CPU desktop UI and native Win32 system tray
│   └── ghostdpi-android/  # MIT Rust Android DPI/DoH SOCKS5 engine (arm64-v8a, armeabi-v7a, x86_64)
├── engine/                # MIT C11 WinDivert packet & DoH engine source code
├── assets/                # Brand mark (logo.svg/png), setup art, and Onest SIL OFL 1.1 fonts
├── app/                   # Application icon (ghostdpi.ico)
├── licenses/              # Third-party and binary licenses (WinDivert, hev-socks5-tunnel, Onest, GPL-3.0)
├── scripts/               # Windows & Android build, packaging, signing, and logo scripts
└── vendor/                # WinDivert SDK headers
```

## Building and packaging
**Windows:** install Visual Studio C++ Build Tools (x64), Rust (`cargo`), and Inno Setup 7, then run:
- `scripts\build.ps1` — compiles `bin\ghostdpi-engine.exe` (`/W4 /sdl /guard:cf`), runs its
  99-check `--self-test`, updates engine SHA-256 hashes in `crates\ghostdpi-core\src\config.rs`,
  runs `cargo test --workspace`, and builds `bin\GhostDPI.exe` (`+crt-static`, pure CPU Slint).
- `scripts\package.ps1` — verifies SHA-256 hashes, DLL dependencies (zero WebView2/VCRUNTIME/GPU),
  and setup encoding, then produces `dist\GhostDPI-<version>-win64.zip`,
  `dist\GhostDPI-Setup-<version>.exe`, and `.sha256` files for both.
- `scripts\make-logo.ps1` — redraws `app\ghostdpi.ico` and setup images from `assets\logo.svg`.

**Android:** install JDK 21, Android SDK 36 + NDK 28.2.13676358, Rust Android targets, and
`cargo-ndk`, then run:
- `scripts\build-android.ps1 -BuildType release` — runs Rust & JUnit tests, cross-compiles
  `libghostdpi_android.so` and `libhev-socks5-tunnel.so` for 3 ABIs with 16 KB page alignment, and
  assembles the R8-minified APK.
- `scripts\sign-android.ps1` — aligns (`zipalign -P 16 4`), signs interactively with your local
  release keystore (`apksigner`), verifies the signature, and writes `dist\GhostDPI-Android-<ver>.apk`
  plus `.sha256`.
