# ForgePack v3.1

A fast, native Rust Windows installer builder compatible with Inno Setup (`.iss`) scripts — supporting both **ultra-small single-file `.exe` installers** and **constant-RAM multi-volume spanning (`DiskSpanning=yes`) for tens of GBs of data**.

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

## Benchmarks

Run the reproducible local benchmark suite comparing ForgePack against Inno Setup and PyInstaller:

```bash
python benchmarks/benchmark_suite.py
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
