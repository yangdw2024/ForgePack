# ForgePack v3.1.0

A fast, native Rust Windows installer builder compatible with Inno Setup (`.iss`) scripts — supporting both **ultra-small single-file `.exe` installers** and **constant-RAM multi-volume spanning (`DiskSpanning=yes`) for tens of GBs of data**.

## Features

- **Native Win32 Setup Stub (`forge-stub.exe`)**: ~713 KB zero-dependency runtime with PerMonitorV2 high-DPI 5-step wizard, `/SILENT` + `/DIR="..."` automation, and fast detached two-stage self-deleting uninstaller (`unins000.exe`).
- **Multi-10GB Disk Spanning (`DiskSpanning=yes`, `DiskSliceSize`)**: Automatically or explicitly splits huge payloads into `<Setup>-1.bin`, `<Setup>-2.bin`, ... volumes with per-volume CRC32 and constant ~64 KB streaming RAM (verified up to 5.0 GiB).
- **Multi-Algorithm Solid Compression**: `store` / `none`, `zlib` / `zip`, and pure-Rust `brotli` (`lzma2` alias).
- **PE Resource Injection & Authenticode Support**: Native custom `SetupIconFile=*.ico`, UAC `PrivilegesRequired=admin|lowest` manifest, Authenticode-aware EOF footer, and `SignTool=...` post-build hook.
- **Native CLI (`forgecc.exe`) & GUI IDE (`forge-studio.exe`)**: Fast CLI compiler and 5-tab Win32 IDE.

## Quick Start

```bash
# Single-file installer with Brotli compression & custom icon
forgecc examples/MyProgram.iss -O output -F MySetup -C brotli --icon assets/forgepack.ico

# Multi-GB installer with 1.5 GB disk spanning
forgecc big_dataset.iss -O output -F BigSetup --disk-spanning --slice-size 1500M -C store

# Silent installation & fast uninstallation
MySetup.exe /SILENT /DIR="C:\MyApp"
C:\MyApp\unins000.exe /SILENT
```
