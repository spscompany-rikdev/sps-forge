#!/usr/bin/env python3
"""
Standalone generator & verifier for a random 26-digit SPS Forge update key.

Usage:
    python gen_26_update_key.py               # Generate a new 26-digit secret key + SHA-256 hash
    python gen_26_update_key.py --alnum       # Optional: 26-character alphanumeric key (stronger)
    python gen_26_update_key.py --verify KEY HASH   # Verify a key against a stored SHA-256 hash

Security note:
    - Keep the RAW 26-digit key SECRET (paste into GitHub Secret: SPS_FORGE_UPDATE_KEY_26).
    - Only commit/embed the SHA-256 HASH inside the app or update manifest verifier.
    - Never commit the raw secret key to Git.
"""
from __future__ import annotations

import argparse
import hashlib
import hmac
import secrets
import string
import sys
from pathlib import Path


def generate_key(length: int = 26, alnum: bool = False) -> str:
    alphabet = (string.ascii_uppercase + string.digits) if alnum else string.digits
    return "".join(secrets.choice(alphabet) for _ in range(length))


def hash_key(key: str) -> str:
    return hashlib.sha256(key.strip().encode("utf-8")).hexdigest()


def verify_key(candidate: str, expected_sha256: str) -> bool:
    actual = hash_key(candidate)
    return hmac.compare_digest(actual.lower(), expected_sha256.strip().lower())


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate or verify a 26-digit SPS Forge update key.")
    parser.add_argument("--alnum", action="store_true", help="Generate 26 uppercase alphanumeric characters instead of digits only.")
    parser.add_argument("--save", action="store_true", help="Save secret key and public hash to sps_forge_keys/ (make sure it is in .gitignore).")
    parser.add_argument("--verify", nargs=2, metavar=("KEY", "SHA256"), help="Verify a key against its SHA-256 hash.")
    args = parser.parse_args()

    if args.verify:
        key, expected = args.verify
        ok = verify_key(key, expected)
        print("VALID" if ok else "INVALID")
        return 0 if ok else 1

    key = generate_key(26, alnum=args.alnum)
    digest = hash_key(key)
    grouped = "-".join(key[i:i + 4] for i in range(0, len(key), 4))

    print("=" * 68)
    print("SPS Forge 26-Digit Update Verification Key Generated")
    print("=" * 68)
    print(f"Secret Key (RAW - KEEP PRIVATE) : {key}")
    print(f"Formatted (for easy reading)    : {grouped}")
    print(f"SHA-256 Hash (SAFE to commit)   : {digest}")
    print()
    print("How to set it up safely:")
    print("1. Open https://github.com/spscompany-rikdev/sps-forge")
    print("   -> Settings -> Secrets and variables -> Actions -> New repository secret")
    print("2. Secret Name  : SPS_FORGE_UPDATE_KEY_26")
    print("3. Secret Value : paste the RAW 26-digit Secret Key above")
    print("4. Put ONLY the SHA-256 Hash inside your app / update verifier.")
    print("5. NEVER commit the raw secret key to Git or share it publicly.")
    print("=" * 68)

    if args.save:
        out_dir = Path("sps_forge_keys")
        out_dir.mkdir(parents=True, exist_ok=True)
        (out_dir / "update_key_26_SECRET.txt").write_text(key + "\n", encoding="utf-8")
        (out_dir / "update_key_26_sha256.txt").write_text(digest + "\n", encoding="utf-8")
        print(f"Saved files to {out_dir.resolve()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
