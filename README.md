# ForgePack v3.0

A fast, native Rust Windows single-file installer builder compatible with Inno Setup (`.iss`) scripts.

> **Maintenance Status**: ForgePack v3.0 has completed its core native Rust architecture and entered **low-frequency maintenance mode**. Core `.iss` parsing, solid streaming compression, single-file Win32 setup/uninstall execution, and CI regression checks are complete and frozen; no full Inno Setup Pascal Script parity chase is planned.

## Features

- **Ultra-Small Single-File Stub (`forge-stub.exe`)**: ~476 KB native Win32 runtime with zero external dependencies, embedded multi-resolution icon, PerMonitorV2 high-DPI 5-step wizard, `/SILENT` + `/DIR="..."` automation, and two-stage self-deleting uninstaller (`unins000.exe`).
- **Native CLI Compiler (`forgecc.exe`)**: Millisecond `.iss` compilation with 32-byte EOF footer (`TRAESET3` / `TRAEUNI3`), solid `zlib` streaming, and `CRC32` integrity verification.
- **Native GUI IDE (`forge-studio.exe`)**: 5-tab Win32 studio with smart folder import and bidirectional `.iss` script synchronization.

## Quick Start

```bash
# Install via npm or PyPI (Windows x64)
npm install -g @yangdw2024/forgepack
# or: pip install forgepack

# Compile an .iss script into a single-file Setup.exe
forgecc examples/MyProgram.iss -O output -F MySetup

# Silent installation & self-deleting uninstallation
MySetup.exe /SILENT /DIR="C:\MyApp"
C:\MyApp\unins000.exe /SILENT
```

## Architecture

- `crates/trae-core`: `.iss` AST parser/generator, path constant expander, 32-byte EOF footer, solid stream packer/extractor with `CRC32`, and single-file `.exe` builder.
- `crates/trae-stub`: Native Win32 GUI wizard + `/SILENT` CLI + two-stage self-deleting uninstaller.
- `crates/traecc`: Native CLI compiler (`forgecc`).
- `crates/trae-studio`: Native Win32 GUI IDE (`forge-studio`).

## Ecosystem Boundary (`ForgePack` vs `LexiPatch`)

- **`ForgePack`** is an independent, general-purpose Windows application installer builder (Inno Setup `.iss` format, Start Menu/Desktop shortcuts, Add/Remove Programs uninstaller).
- **`LexiPatch`** is an independent software localization & translation platform with its own dedicated `patcher-stub` (designed specifically for i18n file-overlay patching, target directory auto-detection, and `.transcore_backup/` one-click rollback). `LexiPatch` does **not** depend on `ForgePack` (`trae-core` / `forgecc`) as an underlying packaging dependency.

## Known Scope & Limitations

- Targets core Inno Setup `.iss` sections (`[Setup]`, `[License]`, `[Files]`, `[Icons]`, `[Registry]`, `[Run]`) and `zlib` solid compression.
- Does not implement `[Code]` Pascal Script execution, dynamic target `.exe` PE resource (`RT_GROUP_ICON` / `RT_VERSION`) rewriting, or `signtool` Authenticode automation.

## License

MIT
