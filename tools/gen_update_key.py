#!/usr/bin/env python3
"""
Generate an Ed25519 signing keypair for SPS Forge signed auto-updates.

Usage:
    python tools/gen_update_key.py

Requirements:
    pip install cryptography

Outputs:
    keys/sps_forge_private_key.pem  -> KEEP SECRET! Paste into GitHub secret: SPS_FORGE_UPDATE_PRIVATE_KEY
    keys/sps_forge_public_key.hex   -> Safe to commit inside rust/sps_forge_core/update_pubkey.txt
"""
from __future__ import annotations

import os
import sys
from pathlib import Path


def main() -> int:
    try:
        from cryptography.hazmat.primitives import serialization
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError:
        print("Missing 'cryptography' package. Install it with:")
        print("    pip install cryptography")
        return 1

    out_dir = Path("sps_forge_keys")
    out_dir.mkdir(parents=True, exist_ok=True)
    priv_path = out_dir / "sps_forge_private_key.pem"
    pub_path = out_dir / "sps_forge_public_key.hex"

    if priv_path.exists():
        print(f"Refusing to overwrite existing key: {priv_path}")
        print("Delete or move it first if you intentionally want a brand-new key.")
        return 2

    priv = Ed25519PrivateKey.generate()
    pub = priv.public_key()

    priv_pem = priv.private_bytes(
        encoding=serialization.Encoding.PEM,
        format=serialization.PrivateFormat.PKCS8,
        encryption_algorithm=serialization.NoEncryption(),
    )
    pub_raw = pub.public_bytes(
        encoding=serialization.Encoding.Raw,
        format=serialization.PublicFormat.Raw,
    )
    pub_hex = pub_raw.hex()

    priv_path.write_bytes(priv_pem)
    try:
        os.chmod(priv_path, 0o600)
    except OSError:
        pass
    pub_path.write_text(pub_hex + "\n", encoding="utf-8")

    print("=" * 68)
    print("SPS Forge Ed25519 Update Keypair Generated")
    print("=" * 68)
    print(f"Private key (SECRET!): {priv_path.resolve()}")
    print(f"Public key  (safe)   : {pub_path.resolve()}")
    print(f"Public key hex       : {pub_hex}")
    print()
    print("NEXT STEPS (add to GitHub):")
    print("1. Open your SPS Forge GitHub repo -> Settings -> Secrets and variables -> Actions")
    print("2. Click 'New repository secret'")
    print("3. Name : SPS_FORGE_UPDATE_PRIVATE_KEY")
    print(f"4. Value: Copy the ENTIRE contents of {priv_path}")
    print("5. Copy the public key hex above into rust/sps_forge_core/update_pubkey.txt and commit it.")
    print("6. NEVER commit sps_forge_keys/sps_forge_private_key.pem to Git!")
    print("=" * 68)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
