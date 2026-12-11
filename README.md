# ForgePack v3.1.1

[![CI](https://github.com/yangdw2024/ForgePack/actions/workflows/ci.yml/badge.svg)](https://github.com/yangdw2024/ForgePack/actions/workflows/ci.yml)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.24932715.svg)](https://doi.org/10.5281/zenodo.24932715)
[![PyPI](https://img.shields.io/pypi/v/forgepack)](https://pypi.org/project/forgepack/)
[![npm](https://img.shields.io/npm/v/@yangdw2024/forgepack)](https://www.npmjs.com/package/@yangdw2024/forgepack)
[![Discussions](https://img.shields.io/github/discussions/yangdw2024/ForgePack)](https://github.com/yangdw2024/ForgePack/discussions)
[![Release](https://img.shields.io/github/v/release/yangdw2024/ForgePack?style=flat-square&color=2563eb&label=Release)](https://github.com/yangdw2024/ForgePack/releases) [![Website](https://img.shields.io/badge/Website-Live_Portal-2563eb?style=flat-square&logo=githubpages&logoColor=white)](https://yangdw2024.github.io/ForgePack/) [![License](https://img.shields.io/github/license/yangdw2024/ForgePack?style=flat-square)](LICENSE) [![Platform](https://img.shields.io/badge/platform-Windows-475569?style=flat-square)](https://yangdw2024.github.io/ForgePack/)

A fast, native Rust Windows installer builder compatible with Inno Setup (`.iss`) scripts — supporting both **ultra-small single-file `.exe` installers** and **constant-RAM multi-volume spanning (`DiskSpanning=yes`) for tens of GBs of data**.

![ForgePack CLI Demo](docs/media/demo.gif)

> Have feedback, feature requests, or Windows deployment questions? Join **[GitHub Discussions](https://github.com/yangdw2024/ForgePack/discussions)** or open an **[Issue](https://github.com/yangdw2024/ForgePack/issues)**.

## At-a-Glance Comparison

| Capability / Measured Metric | ForgePack v3.1.1 (Rust + Win32) | Inno Setup 7 (`ISCC.exe`) | PyInstaller (`--onefile`) |
| :--- | :--- | :--- | :--- |
| **Target Use Case** | Dedicated single-file & multi-volume app installers | Mature Windows installer builder | Python runtime self-extractor |
| **Minimal Overhead** (`Tier 0` / hello) | **714,586 B** (~0.68 MiB) | 2,089,156 B (~1.99 MiB) | 8,502,529 B (~8.11 MiB, minimal script) |
| **500 MiB Solid Build** (`brotli/4` vs `lzma2/fast`) | **2.51 s** (**200.69 MiB**) | 11.06 s (202.05 MiB) | N/A (not an app installer; 4 GB PE limit) |
| **5.0 GiB Multi-Volume** (`1.5G` span, `store` vs `none`) | **407.6 s** build / **519.9 s** install | 515.2 s build / 663.2 s install | Unsupported (>4 GB PE limit) |
| **Multi-GB Uninstall** (`5.0 GiB` cleanup) | **160.0 ms** (`store`) / **224.2 ms** (`zlib/1`) | 953.0 ms (`none`) / 1,396.2 ms (`zip/1`) | No uninstaller / Add-Remove entry |
| **Theme & Typography System** | **8 Dark/Light Themes × 7 Accents × 7 ClearType Fonts** | Classic Win95/Win10 dialog | CLI / console only |
| **Streaming RAM (`DiskSpanning=yes`)** | **~64 KB constant** | Low-memory disk spanning | Extracts into `%TEMP%\_MEI` at launch |
| **`.iss` Script Compatibility** | Core sections + constants + CLI + GUI | Full `.iss` + `[Code]` Pascal Script | N/A (`.spec` / Python CLI) |

<p align="center">
  <img src="assets/forge-studio.png" width="760" alt="ForgePack Studio v3.1 Modern Win32 IDE" />
  <br />
  <img src="assets/forge-wizard.png" width="540" alt="ForgePack Setup Wizard v3.1 Themeable Installer" />
</p>

## Features

- **Ultra-Small Native Win32 Stub (`forge-stub.exe`)**: Zero external dependencies, PerMonitorV2 high-DPI 5-step wizard, `/SILENT` + `/DIR="..."` automation, and instant detached two-stage self-deleting uninstaller (`unins000.exe`).
- **Multi-10GB Disk Spanning (`DiskSpanning=yes`, `DiskSliceSize`)**: Automatically or explicitly splits huge archives into `<Setup>-1.bin`, `<Setup>-2.bin`, ... volumes (default 1.5 GB slices, safely bypassing the Windows 2 GB / 4 GB PE loader ceiling) with per-volume CRC32 and constant ~64 KB streaming RAM.
- **Multi-Algorithm Solid Compression**: Supports `store` / `none` (zero-CPU GB/s streaming for pre-compressed models/media), `zlib` / `zip` (fast balanced default), and `brotli` / `lzma2` (high-density pure-Rust Brotli solid compression).
- **PE Resource Injection & Authenticode Support**: Native Win32 `BeginUpdateResourceW` injection for custom `SetupIconFile=*.ico` and dynamic UAC `PrivilegesRequired=admin|lowest` manifests; Authenticode-aware EOF footer discovery + `SignTool=...` post-build hook.
- **Native CLI (`forgecc.exe`) & GUI IDE (`forge-studio.exe`)**: Millisecond CLI compilation and 5-tab Win32 studio with bidirectional `.iss` script sync.

## Quick Start

```bash
# Install via npm or PyPI (Windows x64)
npm install -g @yangdw2024/forgepack
# or: pip install forgepack

# Single-file installer with Brotli compression & custom icon
forgecc examples/MyProgram.iss -O output -F MySetup -C brotli --icon assets/forgepack.ico

# Multi-10GB installer with 1.5 GB disk spanning
forgecc big_dataset.iss -O output -F BigSetup --disk-spanning --slice-size 1500M -C store

# Silent installation & fast self-deleting uninstallation
MySetup.exe /SILENT /DIR="C:\MyApp"
C:\MyApp\unins000.exe /SILENT
```

## Benchmarks (Real Windows x64 Head-to-Head vs Inno Setup 7)

All numbers below were measured end-to-end on Windows 11 x64 (`forgecc.exe` v3.1 vs Inno Setup 7 `ISCC.exe`): build time, total package bytes, silent install (`/SILENT` / `/VERYSILENT`), full file-count & byte-count verification, and silent self-deleting uninstallation.

### Single-File Packaging (`16 B` to `500 MiB`)

| Tier (Payload) | Tool / Compression | Build Time | Total Output Size | Silent Install | Uninstall |
| :--- | :--- | ---: | ---: | ---: | ---: |
| **Tier 0** (`1 file, 16 B`) | **ForgePack `brotli`** | **5.5 ms** | **714,586 B** (~0.68 MiB) | **70.6 ms** | **99.7 ms** |
| | Inno Setup 7 `lzma2` | 389.8 ms | 2,089,156 B (~1.99 MiB) | 355.1 ms | 781.5 ms |
| **Tier 1** (`10 files, 1.02 MiB`) | **ForgePack `brotli`** | **15.5 ms** | **1,501,803 B** | **109.2 ms** | **112.0 ms** |
| | Inno Setup 7 `lzma2` | 506.1 ms | 2,877,271 B | 435.8 ms | 793.6 ms |
| **Tier 2** (`200 files, 14.84 MiB`) | **ForgePack `brotli`** | **96.1 ms** | **5,850,521 B** | **191.5 ms** | **142.3 ms** |
| | Inno Setup 7 `lzma2` | 778.2 ms | 7,220,276 B | 604.7 ms | 727.9 ms |
| **Tier 3** (`1,000 × 1 KB`) | **ForgePack `zlib/9`** | **32.8 ms** | 792,946 B | 241.5 ms | 173.7 ms |
| | **ForgePack `brotli`** | 43.5 ms | **788,271 B** | **230.9 ms** | **157.2 ms** |
| | Inno Setup 7 `lzma2` | 517.6 ms | 2,129,941 B | 874.1 ms | 806.2 ms |
| **Tier 4** (`25 files, 500.0 MiB`) | **ForgePack `brotli/4`** | **2.51 s** | **200.69 MiB** | 8.80 s | 7.64 s |
| *(300 MiB JSONL + 200 MiB bin)* | **ForgePack `zlib/6`** | **6.61 s** | 201.74 MiB | **6.89 s** | 7.46 s |
| | Inno Setup 7 `lzma2/fast` | 11.06 s | 202.05 MiB | 10.77 s | **1.36 s** |
| | Inno Setup 7 `zip/6` | 8.83 s | 203.09 MiB | 12.03 s | **1.23 s** |

### Multi-Volume Spanning (`5.0 GiB`, Exceeding 4 GB PE Limit)

Payload: 10 × 512 MiB files (`5,368,709,120` bytes = 1.5 GiB text corpus + 3.5 GiB high-entropy `.safetensors` weights), `DiskSpanning=yes` with `1.5 GB` slice limit:

| Tool / Config | Build Time | Total Output Size (Slices) | Silent Install | Uninstall |
| :--- | ---: | ---: | ---: | ---: |
| **ForgePack `store + 1.5G span`** | **407.57 s** | **5.00 GiB** (4 vols) | **519.93 s** | **160.0 ms** |
| Inno Setup 7 `none + 1.5G span` | 515.24 s | 5.00 GiB (4 vols) | 663.15 s | 953.0 ms |
| **ForgePack `zlib/1 + 1.5G span`** | **577.41 s** | 3.51 GiB (3 vols) | **483.93 s** | **224.2 ms** |
| Inno Setup 7 `zip/1 + 1.5G span` | 590.13 s | **3.51 GiB** (3 vols) | 576.18 s | 1,396.2 ms |

*Notes*: Single-file `store` on 500 MiB is currently slower to build (`17.09 s`) than `zlib/6` / `brotli/4` because unspanning single-file builds stage via `%TEMP%`, and 500 MiB uninstall cleanup varied (`~7.1–7.6 s`) under NTFS/Defender handle pressure; multi-volume builds stream directly to slices with ~64 KB RAM.

Run the reproducible local benchmark suite yourself:

```bash
# Tiers 0-3 (small/medium + PyInstaller baseline)
python benchmarks/benchmark_suite.py

# Tiers 4-5 (500 MiB single-file & 5.0 GiB multi-volume; requires >= 20 GB free disk)
python benchmarks/benchmark_suite.py --large --work-dir <path-with-20GB-free>
```

## Architecture

- `crates/trae-core`: `.iss` AST parser/generator, path constant expander, Authenticode-safe 32-byte EOF footer, `Store`/`Zlib`/`Brotli` solid stream packer & `MultiVolumeReader` / `VolumeSliceWriter`, and Win32 PE resource injector.
- `crates/trae-stub`: Native Win32 GUI wizard + `/SILENT` CLI + detached two-stage self-deleting uninstaller.
- `crates/traecc`: Native CLI compiler (`forgecc`).
- `crates/trae-studio`: Native Win32 GUI IDE (`forge-studio`).

## Ecosystem Boundary (`ForgePack` vs `LexiPatch`)

- **`ForgePack`** is an independent, general-purpose Windows application installer builder (Inno Setup `.iss` format, single-file or multi-volume `.bin` spanning, Start Menu/Desktop shortcuts, Add/Remove Programs uninstaller).
- **`LexiPatch`** is an independent software localization & translation platform with its own dedicated `patcher-stub` (designed for i18n file-overlay patching, target directory auto-detection, and `.transcore_backup/` one-click rollback). `LexiPatch` does **not** depend on `ForgePack`.

## Known Scope & Limitations

- Targets core Inno Setup `.iss` sections (`[Setup]`, `[License]`, `[Files]`, `[Icons]`, `[Registry]`, `[Run]`).
- Does not implement `[Code]` Pascal Script execution.

## License

MIT

---

## Governance & Resources

- **Interactive Website**: [https://yangdw2024.github.io/ForgePack/](https://yangdw2024.github.io/ForgePack/)
- **Trust & Policies**: [Security Policy](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Code of Conduct](CODE_OF_CONDUCT.md) · [Changelog](CHANGELOG.md)
