#!/usr/bin/env python3
"""
Sign a release as an "update notice" for SPS Forge's Ed25519 signature verification
(rust/sps_forge_core/src/lib.rs: parse_signed_update_notice / verify_update_signature).

This is the missing piece that ties gen_update_key.py's keypair to something usable: that
script only generates the keys, it never produced a signed notice. This script does.

Usage:
    python tools/sign_update.py \
        --version 3.3.0 \
        --url https://github.com/spscompany-rikdev/sps-forge/releases/download/v3.3.0/SPSForge-win64.zip \
        --file /path/to/the/exact/release/asset.zip \
        --private-key sps_forge_keys/sps_forge_private_key.pem \
        --out SPS_FORGE_UPDATE_3.3.0.txt

Requirements:
    pip install cryptography

What it does:
    1. Computes the SHA-256 of --file (the exact release asset you're publishing).
    2. Builds the canonical message "version=...\\nurl=...\\nsha256=..." (must match
       byte-for-byte what verify_update_signature() reconstructs on the verifying side).
    3. Signs that message with your Ed25519 private key.
    4. Writes a notice file with version=/url=/sha256=/sig= lines — the exact format
       parse_signed_update_notice() expects.

IMPORTANT — read this before relying on it:
    As shipped, nothing in the app automatically fetches or checks a notice file produced by
    this script. The real auto-update check in cpp/src/main.cpp and native-gui/src/main.rs only
    compares version tag strings from the GitHub Releases API and links you to the releases
    page for manual download. The Ed25519 verification code in sps_forge_core exists and is
    correct, but nothing calls it yet. Until you wire that up, this script is useful for:
      - publishing a notice file alongside each GitHub release so anyone (or a script) can
        verify a downloaded asset's authenticity + integrity offline, e.g. via a small helper
        calling sps_forge_verify_update(notice_text, pubkey_hex), or
      - having the signed-update pipeline ready to wire into an automatic check later.
"""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def load_private_key(path: Path):
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    priv_bytes = path.read_bytes()
    private_key = serialization.load_pem_private_key(priv_bytes, password=None)
    if not isinstance(private_key, Ed25519PrivateKey):
        raise ValueError("That private key file is not an Ed25519 key (wrong file?).")
    return private_key


def sign_one(private_key, version: str, url: str, file_path: Path) -> tuple[str, str]:
    """Returns (sha256_hex, sig_hex) for file_path under the given version+url."""
    digest = sha256_file(file_path)
    # MUST exactly match the message both verify_update_signature() (Rust) and
    # verify_update_signature_native() (C++, cpp/src/main.cpp) reconstruct:
    #   "version={version}\nurl={url}\nsha256={sha256}"
    message = f"version={version}\nurl={url}\nsha256={digest}".encode("utf-8")
    signature = private_key.sign(message)
    return digest, signature.hex()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--version", required=True, help="Release version, e.g. 3.3.0")
    ap.add_argument("--private-key", required=True, type=Path, help="Path to sps_forge_private_key.pem from gen_update_key.py")

    single = ap.add_argument_group("single-file mode")
    single.add_argument("--url", help="Public https:// URL the release asset will be downloaded from")
    single.add_argument("--file", type=Path, help="Path to the exact release asset file to hash and sign for")
    single.add_argument("--out", type=Path, help="Output notice file path, e.g. SPS_FORGE_UPDATE_3.3.0.txt")

    batch = ap.add_argument_group("batch mode (used automatically by CI — signs every file in a release)")
    batch.add_argument("--batch", action="store_true", help="Sign every file in --assets-dir instead of a single --file")
    batch.add_argument("--assets-dir", type=Path, help="Directory of built release assets to sign (batch mode)")
    batch.add_argument("--repo", help="owner/name, used to build each asset's download URL (batch mode)")
    batch.add_argument("--tag", help="Git tag for this release, e.g. v3.3.0 (batch mode)")
    args = ap.parse_args()

    try:
        import cryptography  # noqa: F401
    except ImportError:
        print("Missing 'cryptography' package. Install it with:\n    pip install cryptography")
        return 1

    if not args.private_key.exists():
        print(f"--private-key does not exist: {args.private_key}")
        return 2
    try:
        private_key = load_private_key(args.private_key)
    except ValueError as e:
        print(str(e))
        return 2

    if args.batch:
        if not args.assets_dir or not args.repo or not args.tag:
            print("Batch mode needs --assets-dir, --repo, and --tag.")
            return 2
        if not args.assets_dir.is_dir():
            print(f"--assets-dir does not exist: {args.assets_dir}")
            return 2
        signed = 0
        for f in sorted(args.assets_dir.iterdir()):
            if not f.is_file() or f.name.endswith(".notice.txt"):
                continue
            url = f"https://github.com/{args.repo}/releases/download/{args.tag}/{f.name}"
            digest, sig_hex = sign_one(private_key, args.version, url, f)
            notice_path = args.assets_dir / f"{f.name}.notice.txt"
            notice_path.write_text(
                f"version={args.version}\nurl={url}\nsha256={digest}\nsig={sig_hex}\n", encoding="utf-8"
            )
            print(f"Signed {f.name} -> {notice_path.name}  (sha256={digest[:16]}...)")
            signed += 1
        print(f"Done: {signed} asset(s) signed in {args.assets_dir}.")
        return 0

    # Single-file mode (manual use)
    if not args.url or not args.file or not args.out:
        print("Single-file mode needs --url, --file, and --out (or pass --batch for CI-style batch signing).")
        return 2
    if not args.file.exists():
        print(f"--file does not exist: {args.file}")
        return 2
    if not args.url.startswith("https://"):
        print("--url must start with https:// (the app's parser rejects anything else).")
        return 2

    digest, sig_hex = sign_one(private_key, args.version, args.url, args.file)
    notice = f"version={args.version}\nurl={args.url}\nsha256={digest}\nsig={sig_hex}\n"
    args.out.write_text(notice, encoding="utf-8")

    print("=" * 68)
    print("Signed update notice written")
    print("=" * 68)
    print(f"File       : {args.file}")
    print(f"SHA-256    : {digest}")
    print(f"Signature  : {sig_hex}")
    print(f"Notice file: {args.out.resolve()}")
    print("=" * 68)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
