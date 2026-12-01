#!/usr/bin/env python3
"""
Reproducible Installer & Packager Benchmark Suite for ForgePack.

Compares ForgePack (Rust native single-file stub + solid zlib stream)
against Inno Setup (ISCC) and PyInstaller (--onefile baseline) across
standardized payload tiers:
  - Tier 0: Stub overhead (16 B marker file)
  - Tier 1: Small utility app (~1 MB, 10 files)
  - Tier 2: Medium desktop app (~15 MB, 200 files, mixed compressible/binary)
  - Tier 3: Many small files stress test (1,000 x 1 KB across 20 subdirs)

Usage:
  python benchmarks/benchmark_suite.py --iscc "<path-to-ISCC.exe>" --json benchmarks/results.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any


REPO_ROOT = Path(__file__).resolve().parent.parent


def find_forgecc(explicit: str | None) -> Path | None:
    candidates: list[Path] = []
    if explicit:
        candidates.append(Path(explicit))
    env_p = os.environ.get("FORGECC_PATH")
    if env_p:
        candidates.append(Path(env_p))
    candidates.extend([
        REPO_ROOT / "target" / "release" / "forgecc.exe",
        REPO_ROOT / "release" / "forgecc.exe",
    ])
    which_p = shutil.which("forgecc")
    if which_p:
        candidates.append(Path(which_p))
    for c in candidates:
        if c.is_file():
            return c
    return None


def find_iscc(explicit: str | None) -> Path | None:
    candidates: list[Path] = []
    if explicit:
        candidates.append(Path(explicit))
    env_p = os.environ.get("ISCC_PATH")
    if env_p:
        candidates.append(Path(env_p))
    which_p = shutil.which("iscc") or shutil.which("ISCC")
    if which_p:
        candidates.append(Path(which_p))
    for env_var in ("ProgramFiles(x86)", "ProgramFiles"):
        base = os.environ.get(env_var)
        if base:
            for ver in ("7", "6", "5"):
                candidates.append(Path(base) / f"Inno Setup {ver}" / "ISCC.exe")
    for c in candidates:
        if c.is_file():
            return c
    return None


def deterministic_bytes(seed: str, length: int, compressible: bool) -> bytes:
    if length == 0:
        return b""
    if compressible:
        unit = (f"[{seed}] ForgePack benchmark compressible payload record.\n").encode("utf-8")
        repeats = (length // len(unit)) + 1
        return (unit * repeats)[:length]
    out = bytearray()
    counter = 0
    while len(out) < length:
        digest = hashlib.sha256(f"{seed}:{counter}".encode("utf-8")).digest()
        out.extend(digest)
        counter += 1
    return bytes(out[:length])


def generate_tier_payload(tier: str, root: Path) -> tuple[int, int]:
    root.mkdir(parents=True, exist_ok=True)
    if tier == "tier0_stub_overhead":
        f = root / "marker.txt"
        f.write_bytes(b"ForgePackMarker\n")
        return 1, f.stat().st_size

    if tier == "tier1_small_app":
        specs = [
            ("app.exe", 512 * 1024, False),
            ("core.dll", 256 * 1024, False),
            ("readme.txt", 64 * 1024, True),
            ("config.json", 64 * 1024, True),
            ("docs/guide.md", 64 * 1024, True),
            ("docs/license.txt", 32 * 1024, True),
            ("locales/en.json", 16 * 1024, True),
            ("locales/zh.json", 16 * 1024, True),
            ("assets/theme.css", 16 * 1024, True),
            ("assets/manifest.xml", 8 * 1024, True),
        ]
        total = 0
        for rel, sz, comp in specs:
            p = root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            data = deterministic_bytes(rel, sz, comp)
            p.write_bytes(data)
            total += sz
        return len(specs), total

    if tier == "tier2_medium_app":
        # 200 files, ~15 MB: 10 MB compressible + 5 MB high-entropy binary
        count = 0
        total = 0
        for i in range(150):
            sub = f"resources/mod_{i // 15}"
            rel = f"{sub}/asset_{i:03d}.json"
            p = root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            sz = 68 * 1024  # ~10.2 MB total
            p.write_bytes(deterministic_bytes(rel, sz, True))
            count += 1
            total += sz
        for i in range(50):
            rel = f"bin/lib_{i:02d}.dll"
            p = root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            sz = 100 * 1024  # 5.0 MB total
            p.write_bytes(deterministic_bytes(rel, sz, False))
            count += 1
            total += sz
        return count, total

    if tier == "tier3_many_small_files":
        count = 1000
        total = 0
        for i in range(count):
            rel = f"bucket_{i % 20:02d}/item_{i:04d}.txt"
            p = root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            sz = 1024
            p.write_bytes(deterministic_bytes(rel, sz, True))
            total += sz
        return count, total

    raise ValueError(f"Unknown tier: {tier}")


def count_tree_files(root: Path) -> tuple[int, int]:
    cnt = 0
    total = 0
    for dirpath, _, filenames in os.walk(root):
        for fn in filenames:
            if fn.lower().startswith("unins"):
                continue
            fp = Path(dirpath) / fn
            cnt += 1
            total += fp.stat().st_size
    return cnt, total


def wait_dir_gone(path: Path, timeout_s: float = 15.0) -> float:
    t0 = time.perf_counter()
    while path.exists():
        if time.perf_counter() - t0 > timeout_s:
            return -1.0
        time.sleep(0.05)
    return (time.perf_counter() - t0) * 1000.0


def run_forgepack_bench(
    forgecc: Path,
    stub_exe: Path | None,
    compression: str,
    label: str,
    tier: str,
    payload_dir: Path,
    expected_files: int,
    expected_bytes: int,
    work_dir: Path,
) -> dict[str, Any]:
    work_dir.mkdir(parents=True, exist_ok=True)
    app_name = f"BenchFP_{compression}_{tier}_{os.getpid()}"
    out_dir = work_dir / "out"
    install_dir = work_dir / "installed"
    iss_path = work_dir / "bench.iss"

    iss_text = (
        f"[Setup]\n"
        f"AppName={app_name}\n"
        f"AppVersion=1.0\n"
        f"DefaultDirName={{localappdata}}\\{app_name}\n"
        f"OutputDir={out_dir}\n"
        f"OutputBaseFilename=SetupForgePack\n"
        f"Compression={compression}\n"
        f"PrivilegesRequired=lowest\n\n"
        f"[Files]\n"
        f'Source: "{payload_dir}"; DestDir: "{{app}}"\n'
    )
    iss_path.write_text(iss_text, encoding="utf-8")

    cmd = [str(forgecc), str(iss_path), "-Q"]
    if stub_exe:
        cmd.extend(["--stub", str(stub_exe)])

    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    build_ms = (time.perf_counter() - t0) * 1000.0
    if proc.returncode != 0:
        return {"error": f"forgecc failed: {proc.stderr.strip()}"}

    exe_path = out_dir / "SetupForgePack.exe"
    exe_size = exe_path.stat().st_size

    t1 = time.perf_counter()
    inst_proc = subprocess.run(
        [str(exe_path), "/SILENT", f'/DIR="{install_dir}"'],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    install_ms = (time.perf_counter() - t1) * 1000.0
    if inst_proc.returncode != 0:
        return {"error": f"install failed: rc={inst_proc.returncode}"}

    actual_files, actual_bytes = count_tree_files(install_dir)
    unins_exe = install_dir / "unins000.exe"
    unins_present = unins_exe.is_file()

    t2 = time.perf_counter()
    u_proc = subprocess.run([str(unins_exe), "/SILENT"], capture_output=True, text=True, encoding="utf-8", errors="replace")
    wait_ms = wait_dir_gone(install_dir, 15.0)
    uninstall_ms = (time.perf_counter() - t2) * 1000.0
    clean_uninstall = (u_proc.returncode == 0) and (wait_ms >= 0.0) and (not install_dir.exists())

    return {
        "tool": label,
        "build_ms": round(build_ms, 2),
        "output_bytes": exe_size,
        "ratio_pct": round((exe_size / expected_bytes) * 100.0, 2) if expected_bytes else 0.0,
        "install_ms": round(install_ms, 2),
        "uninstall_ms": round(uninstall_ms, 2),
        "integrity_ok": (actual_files == expected_files and actual_bytes == expected_bytes and unins_present),
        "clean_uninstall": clean_uninstall,
    }


def run_inno_bench(
    iscc: Path,
    compression: str,
    label: str,
    tier: str,
    payload_dir: Path,
    expected_files: int,
    expected_bytes: int,
    work_dir: Path,
) -> dict[str, Any]:
    work_dir.mkdir(parents=True, exist_ok=True)
    app_name = f"BenchIS_{compression}_{tier}_{os.getpid()}"
    out_dir = work_dir / "out"
    install_dir = work_dir / "installed"
    iss_path = work_dir / "bench.iss"

    iss_text = (
        f"[Setup]\n"
        f"AppName={app_name}\n"
        f"AppVersion=1.0\n"
        f"DefaultDirName={{localappdata}}\\{app_name}\n"
        f"OutputDir={out_dir}\n"
        f"OutputBaseFilename=SetupInno\n"
        f"Compression={compression}\n"
        f"SolidCompression=yes\n"
        f"PrivilegesRequired=lowest\n"
        f"Uninstallable=yes\n\n"
        f"[Files]\n"
        f'Source: "{payload_dir}\\*"; DestDir: "{{app}}"; Flags: ignoreversion recursesubdirs createallsubdirs\n'
    )
    iss_path.write_text(iss_text, encoding="utf-8")

    t0 = time.perf_counter()
    proc = subprocess.run([str(iscc), "/Q", str(iss_path)], capture_output=True, text=True, encoding="utf-8", errors="replace")
    build_ms = (time.perf_counter() - t0) * 1000.0
    if proc.returncode != 0:
        return {"error": f"ISCC failed: {proc.stdout} {proc.stderr}".strip()}

    exe_path = out_dir / "SetupInno.exe"
    exe_size = exe_path.stat().st_size

    t1 = time.perf_counter()
    inst_proc = subprocess.run(
        [
            str(exe_path),
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            f'/DIR={install_dir}',
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    install_ms = (time.perf_counter() - t1) * 1000.0
    if inst_proc.returncode != 0:
        return {"error": f"Inno install failed: rc={inst_proc.returncode}"}

    actual_files, actual_bytes = count_tree_files(install_dir)
    unins_exe = install_dir / "unins000.exe"
    unins_present = unins_exe.is_file()

    t2 = time.perf_counter()
    u_proc = subprocess.run(
        [str(unins_exe), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    wait_ms = wait_dir_gone(install_dir, 15.0)
    uninstall_ms = (time.perf_counter() - t2) * 1000.0
    clean_uninstall = (u_proc.returncode == 0) and (wait_ms >= 0.0) and (not install_dir.exists())

    return {
        "tool": label,
        "build_ms": round(build_ms, 2),
        "output_bytes": exe_size,
        "ratio_pct": round((exe_size / expected_bytes) * 100.0, 2) if expected_bytes else 0.0,
        "install_ms": round(install_ms, 2),
        "uninstall_ms": round(uninstall_ms, 2),
        "integrity_ok": (actual_files == expected_files and actual_bytes == expected_bytes and unins_present),
        "clean_uninstall": clean_uninstall,
    }


def run_pyinstaller_baseline(work_dir: Path) -> dict[str, Any] | None:
    if not shutil.which("pyinstaller") and subprocess.run(
        [sys.executable, "-m", "PyInstaller", "--version"], capture_output=True
    ).returncode != 0:
        return None

    work_dir.mkdir(parents=True, exist_ok=True)
    script_path = work_dir / "hello_cli.py"
    script_path.write_text('import sys\nprint("PYI_OK")\n', encoding="utf-8")
    dist_dir = work_dir / "dist"
    build_dir = work_dir / "build"

    t0 = time.perf_counter()
    proc = subprocess.run(
        [
            sys.executable,
            "-m",
            "PyInstaller",
            "--onefile",
            "--noconfirm",
            "--clean",
            "--distpath",
            str(dist_dir),
            "--workpath",
            str(build_dir),
            "--specpath",
            str(work_dir),
            str(script_path),
        ],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    build_ms = (time.perf_counter() - t0) * 1000.0
    if proc.returncode != 0:
        return {"error": f"PyInstaller failed: {proc.stderr[-300:]}"}

    exe_path = dist_dir / "hello_cli.exe"
    exe_size = exe_path.stat().st_size

    # Measure cold launch / self-extraction overhead to _MEI temp dir
    t1 = time.perf_counter()
    r = subprocess.run([str(exe_path)], capture_output=True, text=True, encoding="utf-8", errors="replace")
    launch_ms = (time.perf_counter() - t1) * 1000.0

    return {
        "tool": "PyInstaller --onefile (minimal script)",
        "build_ms": round(build_ms, 2),
        "output_bytes": exe_size,
        "cold_launch_ms": round(launch_ms, 2),
        "ok": r.returncode == 0 and "PYI_OK" in r.stdout,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="ForgePack cross-tool benchmark suite")
    parser.add_argument("--forgecc", help="Path to forgecc.exe")
    parser.add_argument("--stub", help="Path to forge-stub.exe")
    parser.add_argument("--iscc", help="Path to Inno Setup ISCC.exe")
    parser.add_argument("--skip-pyinstaller", action="store_true", help="Skip PyInstaller baseline")
    parser.add_argument("--json", dest="json_out", help="Write JSON report to file")
    args = parser.parse_args()

    forgecc = find_forgecc(args.forgecc)
    if not forgecc:
        print("Error: forgecc.exe not found. Run `cargo build --release --workspace` first.", file=sys.stderr)
        return 1

    stub_exe = Path(args.stub) if args.stub else (forgecc.parent / "forge-stub.exe")
    if not stub_exe.is_file():
        stub_exe = None

    iscc = find_iscc(args.iscc)

    tiers = [
        "tier0_stub_overhead",
        "tier1_small_app",
        "tier2_medium_app",
        "tier3_many_small_files",
    ]

    report: dict[str, Any] = {
        "forgecc": str(forgecc),
        "iscc": str(iscc) if iscc else None,
        "tiers": {},
        "pyinstaller_baseline": None,
    }

    with tempfile.TemporaryDirectory(prefix="forgepack_bench_") as tmp_str:
        tmp = Path(tmp_str)
        for tier in tiers:
            payload_dir = tmp / "payloads" / tier
            file_cnt, raw_bytes = generate_tier_payload(tier, payload_dir)
            results: list[dict[str, Any]] = []

            results.append(
                run_forgepack_bench(
                    forgecc,
                    stub_exe,
                    "zlib/9",
                    "ForgePack v3.1 (zlib/9 solid)",
                    tier,
                    payload_dir,
                    file_cnt,
                    raw_bytes,
                    tmp / f"fp_zlib_{tier}",
                )
            )
            results.append(
                run_forgepack_bench(
                    forgecc,
                    stub_exe,
                    "brotli",
                    "ForgePack v3.1 (brotli solid)",
                    tier,
                    payload_dir,
                    file_cnt,
                    raw_bytes,
                    tmp / f"fp_brotli_{tier}",
                )
            )
            if iscc:
                results.append(
                    run_inno_bench(
                        iscc,
                        "zip/9",
                        "Inno Setup (zip/9 solid)",
                        tier,
                        payload_dir,
                        file_cnt,
                        raw_bytes,
                        tmp / f"is_zip_{tier}",
                    )
                )
                results.append(
                    run_inno_bench(
                        iscc,
                        "lzma2",
                        "Inno Setup (lzma2 solid)",
                        tier,
                        payload_dir,
                        file_cnt,
                        raw_bytes,
                        tmp / f"is_lzma2_{tier}",
                    )
                )

            report["tiers"][tier] = {
                "file_count": file_cnt,
                "raw_bytes": raw_bytes,
                "results": results,
            }

        if not args.skip_pyinstaller:
            report["pyinstaller_baseline"] = run_pyinstaller_baseline(tmp / "pyi")

    print("\n=== ForgePack Benchmark Report ===")
    for tier, tdata in report["tiers"].items():
        print(f"\n[{tier}] files={tdata['file_count']} raw={tdata['raw_bytes']:,} bytes")
        print(f"{'Tool':30s} | {'Build(ms)':>10s} | {'Out(bytes)':>12s} | {'Inst(ms)':>10s} | {'Uninst(ms)':>10s} | {'OK':>4s}")
        print("-" * 88)
        for r in tdata["results"]:
            if "error" in r:
                print(f"{r.get('tool','?'):30s} | ERROR: {r['error']}")
            else:
                ok = r["integrity_ok"] and r["clean_uninstall"]
                print(
                    f"{r['tool']:30s} | {r['build_ms']:10.1f} | {r['output_bytes']:12,d} | "
                    f"{r['install_ms']:10.1f} | {r['uninstall_ms']:10.1f} | {str(ok):>4s}"
                )

    if report["pyinstaller_baseline"]:
        pb = report["pyinstaller_baseline"]
        print("\n[PyInstaller --onefile baseline]")
        print(json.dumps(pb, indent=2, ensure_ascii=False))

    if args.json_out:
        out_p = Path(args.json_out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(json.dumps(report, indent=2, ensure_ascii=False), encoding="utf-8")

    return 0


if __name__ == "__main__":
    sys.exit(main())
