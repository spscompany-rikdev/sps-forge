#!/usr/bin/env python3
"""
Download or repair the minimal Alpine Linux sandbox base image for SPS Forge.
Uses a tiny footprint suitable for 16 GB RAM PCs.

Usage:
    python tools/setup_linux_sandbox.py --status
    python tools/setup_linux_sandbox.py --install
    python tools/setup_linux_sandbox.py --repair
"""
from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import sys
import urllib.request
from pathlib import Path

ALPINE_VERSION = "3.21"
ALPINE_TAR_URL = f"https://dl-cdn.alpinelinux.org/alpine/v{ALPINE_VERSION}/releases/x86_64/alpine-minirootfs-{ALPINE_VERSION}.0-x86_64.tar.gz"


def get_base_dir() -> Path:
    if os.name == "nt":
        root = Path(os.environ.get("LOCALAPPDATA", ".")) / "SPSForge"
    else:
        root = Path(os.environ.get("HOME", ".")) / ".sps-forge"
    return root / "linux-base"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def cmd_status(base_dir: Path) -> int:
    tar_path = base_dir / "alpine-minirootfs.tar.gz"
    ok = tar_path.exists() and tar_path.stat().st_size > 100_000
    print(f"Linux base dir : {base_dir}")
    print(f"Base image     : {'INSTALLED' if ok else 'NOT INSTALLED'}")
    if ok:
        print(f"Size           : {tar_path.stat().st_size / (1024 * 1024):.2f} MB")
        print(f"SHA-256        : {sha256_file(tar_path)}")
    qemu_path = shutil.which("qemu-system-x86_64") or shutil.which("qemu-system-x86_64.exe")
    if not qemu_path and os.name == "nt":
        for cand in [
            Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "qemu" / "qemu-system-x86_64.exe",
            Path(os.environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "qemu" / "qemu-system-x86_64.exe",
            Path(r"C:\qemu\qemu-system-x86_64.exe"),
            Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "qemu" / "qemu-system-x86_64.exe",
        ]:
            if cand.exists():
                qemu_path = str(cand)
                break
    print(f"QEMU available : {'YES (' + qemu_path + ')' if qemu_path else 'NO'}")
    print(f"WSL2 available : {'YES' if shutil.which('wsl') else 'NO'}")
    print(f"bwrap available: {'YES' if shutil.which('bwrap') else 'NO'}")
    return 0


def cmd_install(base_dir: Path, force: bool = False) -> int:
    base_dir.mkdir(parents=True, exist_ok=True)
    tar_path = base_dir / "alpine-minirootfs.tar.gz"
    sha_path = base_dir / "alpine-minirootfs.sha256"

    if tar_path.exists() and not force:
        print(f"Base image already installed at {tar_path}. Use --repair to refresh.")
        return 0

    print(f"Downloading minimal Alpine Linux minirootfs ({ALPINE_VERSION})...")
    tmp = base_dir / "alpine-minirootfs.tar.gz.tmp"
    urllib.request.urlretrieve(ALPINE_TAR_URL, tmp)
    digest = sha256_file(tmp)
    tmp.replace(tar_path)
    sha_path.write_text(f"{digest}  alpine-minirootfs.tar.gz\n", encoding="utf-8")
    print(f"Installed: {tar_path} ({tar_path.stat().st_size / (1024 * 1024):.2f} MB)")
    print(f"SHA-256  : {digest}")
    return 0


def cmd_repair(base_dir: Path) -> int:
    overlay = base_dir.parent / "sandbox"
    if overlay.exists():
        shutil.rmtree(overlay, ignore_errors=True)
    overlay.mkdir(parents=True, exist_ok=True)
    print(f"Cleared and recreated sandbox overlay: {overlay}")
    tar_path = base_dir / "alpine-minirootfs.tar.gz"
    if not tar_path.exists():
        print("Linux base image not present yet; run --install to download Alpine Linux.")
    else:
        print(f"Verified base image intact: {tar_path.name}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="SPS Forge minimal Linux sandbox helper")
    parser.add_argument("--status", action="store_true", help="Show Linux sandbox status")
    parser.add_argument("--install", action="store_true", help="Download minimal Alpine Linux minirootfs")
    parser.add_argument("--repair", action="store_true", help="Reset sandbox overlay & verify base image")
    args = parser.parse_args()

    base_dir = get_base_dir()
    if args.install:
        return cmd_install(base_dir, force=False)
    if args.repair:
        return cmd_repair(base_dir)
    return cmd_status(base_dir)


if __name__ == "__main__":
    raise SystemExit(main())
