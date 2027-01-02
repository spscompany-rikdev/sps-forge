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
import urllib.request
from pathlib import Path

ALPINE_VERSION = "3.21"
ALPINE_PATCH = "3.21.0"
ALPINE_TAR_NAME = f"alpine-minirootfs-{ALPINE_PATCH}-x86_64.tar.gz"
ALPINE_TAR_URL = f"https://dl-cdn.alpinelinux.org/alpine/v{ALPINE_VERSION}/releases/x86_64/{ALPINE_TAR_NAME}"
# Official published checksum list for this release (signed by the Alpine project).
# We fetch it over HTTPS and verify our download against it before trusting the image.
ALPINE_SHA256SUMS_URL = f"https://dl-cdn.alpinelinux.org/alpine/v{ALPINE_VERSION}/releases/x86_64/SHA256SUMS"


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


def fetch_expected_sha256() -> str | None:
    """Fetch Alpine's published SHA256SUMS and pull out the digest for our exact tarball.
    Returns None (never raises) if the list can't be fetched or doesn't contain our file,
    so callers can decide how to degrade safely instead of trusting an unverifiable download."""
    try:
        with urllib.request.urlopen(ALPINE_SHA256SUMS_URL, timeout=20) as resp:
            text = resp.read().decode("utf-8", errors="ignore")
    except OSError as exc:
        print(f"Warning: could not fetch official checksum list ({exc}).")
        return None
    for line in text.splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1].lstrip("*") == ALPINE_TAR_NAME:
            return parts[0].lower()
    print("Warning: official checksum list did not list our tarball by name.")
    return None


def cmd_install(base_dir: Path, force: bool = False) -> int:
    base_dir.mkdir(parents=True, exist_ok=True)
    tar_path = base_dir / "alpine-minirootfs.tar.gz"
    sha_path = base_dir / "alpine-minirootfs.sha256"

    if tar_path.exists() and not force:
        print(f"Base image already installed at {tar_path}. Use --repair to verify, or --repair --force to redownload.")
        return 0

    expected = fetch_expected_sha256()

    print(f"Downloading minimal Alpine Linux minirootfs ({ALPINE_PATCH})...")
    tmp = base_dir / "alpine-minirootfs.tar.gz.tmp"
    try:
        urllib.request.urlretrieve(ALPINE_TAR_URL, tmp)
        digest = sha256_file(tmp)

        if expected is None:
            # We could not obtain a trusted checksum to compare against: refuse to install
            # an unverifiable base image rather than silently trusting whatever we fetched.
            tmp.unlink(missing_ok=True)
            print("Refusing to install: no trusted checksum available to verify the download against.")
            print("Check your network connection and try again, or verify manually before retrying.")
            return 3
        if digest != expected:
            tmp.unlink(missing_ok=True)
            print("SECURITY: downloaded image checksum does NOT match the official Alpine checksum.")
            print(f"  expected: {expected}")
            print(f"  got     : {digest}")
            print("The download was discarded. This could mean a corrupted transfer, a stale mirror, or tampering.")
            return 4

        tmp.replace(tar_path)
    finally:
        if tmp.exists():
            tmp.unlink(missing_ok=True)

    sha_path.write_text(f"{digest}  alpine-minirootfs.tar.gz\n", encoding="utf-8")
    print(f"Installed: {tar_path} ({tar_path.stat().st_size / (1024 * 1024):.2f} MB)")
    print(f"SHA-256  : {digest} (verified against official Alpine checksum)")
    return 0


def cmd_repair(base_dir: Path, force: bool = False) -> int:
    overlay = base_dir.parent / "sandbox"
    if overlay.exists():
        shutil.rmtree(overlay, ignore_errors=True)
    overlay.mkdir(parents=True, exist_ok=True)
    print(f"Cleared and recreated sandbox overlay: {overlay}")

    tar_path = base_dir / "alpine-minirootfs.tar.gz"
    sha_path = base_dir / "alpine-minirootfs.sha256"
    if force or not tar_path.exists():
        return cmd_install(base_dir, force=True)

    # Base image exists: actually re-verify it rather than just claiming it's fine.
    recorded = sha_path.read_text(encoding="utf-8").split()[0] if sha_path.exists() else None
    current = sha256_file(tar_path)
    if recorded and current != recorded:
        print("Existing base image failed local integrity check (hash changed on disk).")
        print("Re-downloading...")
        return cmd_install(base_dir, force=True)
    print(f"Verified base image intact: {tar_path.name} ({current})")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="SPS Forge minimal Linux sandbox helper")
    parser.add_argument("--status", action="store_true", help="Show Linux sandbox status")
    parser.add_argument("--install", action="store_true", help="Download minimal Alpine Linux minirootfs")
    parser.add_argument("--repair", action="store_true", help="Reset sandbox overlay & verify base image")
    parser.add_argument("--force", action="store_true", help="With --install/--repair, redownload even if already installed")
    args = parser.parse_args()

    base_dir = get_base_dir()
    if args.install:
        return cmd_install(base_dir, force=args.force)
    if args.repair:
        return cmd_repair(base_dir, force=args.force)
    return cmd_status(base_dir)


if __name__ == "__main__":
    raise SystemExit(main())
