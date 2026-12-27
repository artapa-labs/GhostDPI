<div align="center">

<a href="https://ghostdpi.artapa.com">
  <img src="assets/logo-256.png" width="96" height="96" alt="GhostDPI logo">
</a>

# GhostDPI

**Open-source DPI and encrypted DNS tool for Windows, Android, and iPhone.**
Direct traffic, zero VPN servers, 23 DoH providers, and a built-in speed test.

[![Windows Release](https://img.shields.io/badge/Windows-v2.1.0-10B981?style=flat&labelColor=0D1210)](https://github.com/artapa-labs/GhostDPI/releases/tag/v2.1.0)
[![Android Release](https://img.shields.io/badge/Android-v2.1.0-10B981?style=flat&labelColor=0D1210)](https://github.com/artapa-labs/GhostDPI/releases/tag/android-v2.1.0)
[![iPhone Profiles](https://img.shields.io/badge/iPhone-Zero--VPN_Profiles-0D9488?style=flat&labelColor=0D1210)](https://ghostdpi.artapa.com/#iphone)
[![License](https://img.shields.io/badge/License-MIT_%2F_GPLv3-22302A?style=flat&labelColor=0D1210)](LICENSE)
[![Website](https://img.shields.io/badge/Web-ghostdpi.artapa.com-0D9488?style=flat&labelColor=0D1210)](https://ghostdpi.artapa.com)

[Download for Windows](https://github.com/artapa-labs/GhostDPI/releases/tag/v2.1.0) · [Download for Android](https://github.com/artapa-labs/GhostDPI/releases/tag/android-v2.1.0) · [iPhone Setup Guide](https://ghostdpi.artapa.com/#iphone) · [Official Website](https://ghostdpi.artapa.com)

<br>

<a href="https://ghostdpi.artapa.com">
  <img src="https://ghostdpi.artapa.com/media/ghostdpi/card-en-1920.webp?v=4" width="880" alt="GhostDPI v2.1.0 on Windows and Android">
</a>

</div>

---

GhostDPI opens websites blocked by ISP DPI (Deep Packet Inspection) or DNS filters. Traffic goes straight from your device to the destination server, keeping full line speed and local ping.

## Platforms at a glance

| Platform | Architecture | Background footprint | Highlights |
|---|---|---|---|
| **Windows 10 / 11 (x64)** | Native Rust + Slint pure-CPU GUI (`GhostDPI.exe`) and C11 WinDivert service (`ghostdpi-engine.exe`). Zero PowerShell, zero WebView2/Edge, zero GPU driver dependency. | **0 MB** UI RAM when closed; ~5 to 10 MB engine RAM and ~0% CPU. | 4-step Setup Wizard, 23-provider DoH Speed Race, built-in Internet Speed Test, Site Test, optional Win32 system tray. |
| **Android 8.0+ (API 26+)** | Native Kotlin + Jetpack Compose UI with an isolated `:vpn` Rust core (`libghostdpi_android.so`) and MIT `hev-socks5-tunnel` TUN layer. | **0 MB** UI RAM when swiped closed; local `:vpn` core stays active on boot. | Persistent Keep-Alive DoH pool, 64 KB relay buffers, per-app split tunneling, Quick Settings tile, built-in Speed Test, in-app APK updater. |
| **iPhone / iPad (iOS)** | Local zero-server profiles generated on [ghostdpi.artapa.com/#iphone](https://ghostdpi.artapa.com/#iphone). | No remote proxy or subscription. | One-tap `sing-box` local TLS fragment profile plus Apple `.mobileconfig` encrypted DNS generator. |

## Screenshots

<details open>
<summary><b>Windows 10 / 11 (v2.1.0)</b></summary>
<br>
<table>
  <tr>
    <td width="50%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/win-overview-en-1080.webp?v=5" alt="GhostDPI Windows Overview">
      <br><sub><b>Overview:</b> live protection status, active strategy, memory readout, and quick site check.</sub>
    </td>
    <td width="50%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/win-speed-en-1080.webp?v=5" alt="GhostDPI Windows Speed Test">
      <br><sub><b>Internet Speed Test:</b> measures ping, jitter, download, and upload against your nearest local edge.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/win-dns-en-1080.webp?v=5" alt="GhostDPI Windows DNS Center">
      <br><sub><b>DNS Center (23):</b> filterable DoH catalog, Custom DoH URL, and bounded-parallel live Speed Race.</sub>
    </td>
    <td width="50%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/win-wizard-en-1080.webp?v=5" alt="GhostDPI Windows Setup Wizard">
      <br><sub><b>4-Step Setup Wizard:</b> explicit consent, plain-language DNS goal picker, and automatic line tuning.</sub>
    </td>
  </tr>
</table>
</details>

<details>
<summary><b>Android 8.0+ (v2.1.0)</b></summary>
<br>
<table>
  <tr>
    <td width="25%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/and-home-en-840.webp?v=5" alt="GhostDPI Android Home">
      <br><sub><b>Protection:</b> one-tap toggle, live packet counters, and instant Site Test.</sub>
    </td>
    <td width="25%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/and-speed-en-840.webp?v=5" alt="GhostDPI Android Speed Test">
      <br><sub><b>Speed Test:</b> measures directly or through active GhostDPI protection.</sub>
    </td>
    <td width="25%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/and-dns-en-840.webp?v=5" alt="GhostDPI Android DNS Race">
      <br><sub><b>23-DNS Race:</b> warm Keep-Alive DoH latency benchmark.</sub>
    </td>
    <td width="25%">
      <img src="https://ghostdpi.artapa.com/media/ghostdpi/and-settings-en-840.webp?v=5" alt="GhostDPI Android Background Guide">
      <br><sub><b>Settings:</b> battery survival checklist, DPI profiles, and in-app updater.</sub>
    </td>
  </tr>
</table>
</details>

## Quick start

### Windows 10 / 11

**Setup program (recommended)**
1. Download `GhostDPI-Setup-2.1.0.exe` from the [Windows v2.1.0 release](https://github.com/artapa-labs/GhostDPI/releases/tag/v2.1.0) and run it.
2. Finish the installer into `C:\Program Files\GhostDPI` (optional desktop shortcut included).
3. Keep **Open GhostDPI to measure and install the service** checked on first install. The 4-step wizard lists what GhostDPI changes, lets you choose a DNS goal, measures your connection, and starts the background service. You can close the window afterward.

**Portable ZIP**
Extract `GhostDPI-2.1.0-win64.zip` and launch `GhostDPI.exe`. Run **Setup / Repair Wizard** to install the background service, or open **Diagnostics & Advanced -> Temp Mode & Log -> Run Temporarily** to run without installing a service. Pass `--tray` (or click **Launch System Tray**) for an unelevated tray icon.

**Updates and removal**
Click **Check Updates** in the bottom-left sidebar. GhostDPI downloads the matching installer over HTTPS, checks its SHA-256 against the release `.sha256` file, and updates in place while keeping your saved settings. Uninstall anytime from Windows' Installed Apps or **Diagnostics & Advanced -> Uninstall GhostDPI**.

**Requirements and notes**
- Windows 10 or 11 (64-bit), including stripped builds without Edge or WebView2 (AtlasOS, ReviOS, LTSC), with an administrator account.
- Kaspersky's encrypted connection scanning can conflict with the WinDivert driver; turn off HTTPS scanning or remove Kaspersky if sites fail to open.
- Interface defaults to English, switches to Turkish on Turkish Windows, and can be toggled in the top-right header or via `--lang en` / `--lang tr`.

### Android 8.0+

1. Download `GhostDPI-Android-2.1.0.apk` from the [Android v2.1.0 release](https://github.com/artapa-labs/GhostDPI/releases/tag/android-v2.1.0) (or scan the QR code on [ghostdpi.artapa.com/#android](https://ghostdpi.artapa.com/#android)).
2. Install the APK, grant the local VPN permission, and tap **Auto Tune** or the center shield button.
3. Open **Settings** to complete the one-time battery exemption and Always-On VPN checklist so Android keeps the isolated `:vpn` process running after you swipe the app closed.
4. Check for future releases under **Settings -> Check for Updates** (or track `artapa-labs/GhostDPI` in Obtainium).

Release APKs carry the permanent `CN=Artapa` signing certificate (SHA-256 `638fa7f4767798c617df115a7a799eed30114b0a6162bbd31f0490a1204d0c6b`).

### iPhone and iPad

Open [ghostdpi.artapa.com/#iphone](https://ghostdpi.artapa.com/#iphone) on your iPhone to import a local zero-VPN `sing-box` TLS fragment profile or download a client-generated `.mobileconfig` encrypted DNS profile.

## Desktop interface

| View | Purpose |
|---|---|
| **Overview** | Protection status, active strategy and DNS, background engine memory/CPU, **Install / Repair (Auto)**, **Start / Stop**, quick site check, and mobile guide shortcut. |
| **Setup / Repair Wizard** | 4-step guided onboarding: consent disclosure, DNS goal selection (Auto Speed Test, AdGuard, Quad9, Family Safe, or DPI only), silent strategy and TTL probing, and hosts-file pin check. |
| **DNS Center (23)** | 23 verified DoH providers grouped by Speed, Privacy, Ad Block, Security, and Family Safe; live search, sorting (**Fastest**, **Default**, **A-Z**), **Race All 23** bounded-parallel benchmark (DoH ms + local CDN ms), and **Custom DoH URL** with optional IPv4 bootstrap. |
| **Speed Test** | Built-in native internet speed test measuring ping, jitter, download, and upload against the closest local edge (Fast.com Open Connect primary, Cloudflare fallback) so you can compare line speed with protection on or off. |
| **Site Test & Lists** | Diagnoses DNS blocks, DPI/SNI resets, TLS timeouts, certificate interception, IP blocks, or hosts-file pins; Exclude/Include domain editor with a one-click banking and government exclusion pack. |
| **Diagnostics & Advanced** | Network health checks and one-click fixes (Windows DoH bypass repair, hosts pins, conflicting DPI tools, TCP Auto-Tuning/RSS, anonymized report), 10 DPI presets plus `--fake-md5sig`, `--split-multi`, `--http-hostcase`, custom `--fake-sni`, TTL and QUIC toggles, and embedded Temp Mode with searchable 32 KB log. |

## How it works

- **Minimal intervention:** Auto-measurement tests **Direct (Encrypted DNS Only)** first. When every probe succeeds that way, GhostDPI leaves TCP, TLS, HTTP, and QUIC untouched and only resolves DNS over HTTPS.
- **Stateless Windows DPI engine (C11 + WinDivert):** Splits the opening TLS ClientHello or HTTP request into 2 or 3 out-of-order segments (`--split`, `--split-sni`, `--split-multi`, zero TCP sequence drift), with optional server-discarded decoys (`--fake-badsum`, `--fake-badseq`, `--fake-md5sig` RFC 2385 TCP MD5 option, hop-capped `--fake-ttl` measured from SYN-ACK, and customizable `--fake-sni`), plus `--http-hostcase`.
- **Long post-quantum ClientHellos:** Modern browsers send 1.7 to 1.8 KB ClientHellos that often put the hostname in segment 2. The engine tracks continuation segments so splitting and domain lists still match late hostnames.
- **Stateful Android DPI engine (Rust + TUN):** Runs a local SOCKS5/TUN relay inside an isolated `:vpn` process with TLS record splitting (`tlsrec_sni`, 3-part TLS split, TCP SNI split, OOB split), 64 KB relay buffers, 256 KB TCP socket buffers, and 4 Tokio worker threads.
- **Encrypted DNS (DoH, RFC 8484):** Resolves public UDP port 53 queries over persistent HTTP/2 (Windows) or pooled Keep-Alive HTTPS (Android) with TTL caching, in-flight query coalescing, `HTTPS` (type 65 / ECH) records, 15 direct IP-SAN providers, 8 hostname providers with loop-free in-memory bootstrap, and custom DoH URLs. Local LAN names and Tailscale MagicDNS stay on the local resolver.
- **QUIC handling:** Drops only QUIC v1/v2 Initial packets (UDP 443, Long Header >= 1200 B) while TLS desync is active; disabled in Direct mode.
- **Binary integrity:** Installs into administrator-only `C:\Program Files\GhostDPI` and checks SHA-256 hashes of `ghostdpi-engine.exe`, `WinDivert.dll`, and `WinDivert64.sys` before every install, service start, and temporary run.

## Privacy and security verification

GhostDPI collects zero telemetry, requires no account, and routes no traffic through remote VPN servers. It makes outbound connections only to:
- your selected encrypted DNS provider while DNS protection is on (custom DoH paths are stripped from logs and diagnostic reports);
- probe endpoints during Setup, Diagnostics, and Site Test (`1.1.1.1`, `8.8.8.8`, and test hosts via verified TLS handshakes that close without requesting a page);
- local speed test edges (Fast.com / Cloudflare) only when you start a Speed Test;
- GitHub, only when you click **Check Updates**.

Windows binaries are not code-signed yet, so SmartScreen or antivirus heuristics can warn on a fresh release. Always download from this repository's [Releases](https://github.com/artapa-labs/GhostDPI/releases) page and verify the checksum beside each file:

```powershell
Get-FileHash .\GhostDPI-Setup-2.1.0.exe -Algorithm SHA256
```

Do not disable Microsoft Defender or add exclusions. Report false positives at [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/wdsi/filesubmission) and open an issue here.

## Folder layout

```text
GhostDPI/
├── android/               # Native Kotlin + Jetpack Compose Android app (isolated :vpn process)
├── app/                   # Windows application icon (ghostdpi.ico)
├── assets/                # Brand mark (logo.svg/png), Inno Setup art, and Onest SIL OFL 1.1 fonts
├── bin/                   # Compiled GhostDPI.exe, ghostdpi-engine.exe, and signed WinDivert driver
├── crates/
│   ├── ghostdpi-core/     # MIT Rust core: state, DoH catalog, probes, speed test, SCM, updater
│   ├── ghostdpi-ui/       # GPLv3 Slint pure-CPU desktop UI and native Win32 system tray
│   └── ghostdpi-android/  # MIT Rust Android DPI, pooled DoH, probe, and speed test engine
├── engine/                # MIT C11 WinDivert packet and DoH engine (99-check --self-test)
├── licenses/              # WinDivert, hev-socks5-tunnel, Onest, and GPL-3.0 licenses
├── scripts/               # Build, packaging, Android APK signing, and logo generation scripts
└── vendor/                # WinDivert SDK headers
```

## Building from source

**Windows** (Visual Studio C++ Build Tools x64, Rust `cargo`, Inno Setup 7):
- `scripts\build.ps1`: builds `bin\ghostdpi-engine.exe` (`/W4 /sdl /guard:cf`), runs the 99-check `--self-test`, updates hashes in `crates\ghostdpi-core\src\config.rs`, runs `cargo test --workspace`, and compiles `bin\GhostDPI.exe` (`+crt-static`, pure CPU Slint).
- `scripts\package.ps1`: checks engine SHA-256 hashes, audits DLL imports (zero WebView2, VCRUNTIME, or GPU DLLs), and builds `dist\GhostDPI-<ver>-win64.zip`, `dist\GhostDPI-Setup-<ver>.exe`, and `.sha256` files.
- `scripts\make-logo.ps1`: regenerates `app\ghostdpi.ico` and setup images from `assets\logo.svg`.

**Android** (JDK 21, Android SDK 36 + NDK `28.2.13676358`, Rust Android targets, `cargo-ndk`):
- `scripts\build-android.ps1 -BuildType release`: runs Rust and JUnit tests, cross-compiles `libghostdpi_android.so` and `libhev-socks5-tunnel.so` for `arm64-v8a`, `armeabi-v7a`, and `x86_64` with 16 KB page alignment, and assembles the R8-minified APK.
- `scripts\sign-android.ps1`: runs `zipalign -P 16 4`, signs interactively with your local release keystore (`apksigner`), verifies the signature, and writes `dist\GhostDPI-Android-<ver>.apk` plus `.sha256`.

## License

© 2026 [Artapa](https://artapa.com).

- Source code (`engine/`, `crates/ghostdpi-core/`, `crates/ghostdpi-android/`, `android/`): **MIT License** ([LICENSE](LICENSE))
- Compiled Windows `GhostDPI.exe` GUI binaries: **GNU GPLv3** ([licenses/LICENSE-gpl-3.0.txt](licenses/LICENSE-gpl-3.0.txt))
- Bundled third-party components: [WinDivert](https://github.com/basil00/WinDivert) (**LGPL-3.0**, [licenses/LICENSE-windivert.txt](licenses/LICENSE-windivert.txt)), [hev-socks5-tunnel](https://github.com/heiher/hev-socks5-tunnel) (**MIT**, [licenses/LICENSE-hev-socks5-tunnel.txt](licenses/LICENSE-hev-socks5-tunnel.txt)), and [Onest](https://github.com/simpals/onest) (**SIL OFL 1.1**, [licenses/LICENSE-onest.txt](licenses/LICENSE-onest.txt)).
