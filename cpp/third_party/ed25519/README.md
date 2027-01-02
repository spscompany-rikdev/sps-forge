# Vendored: orlp/ed25519

Source: https://github.com/orlp/ed25519 (zlib license, see LICENSE.txt in this folder).

Only the files needed for **verification** are vendored here (not signing/keypair generation —
SPS Forge signs releases with `tools/sign_update.py`, which uses Python's `cryptography`
library instead, so the private-key-handling code from this library was deliberately left out
of what ships in the app).

This exists so the C++ host (`cpp/src/main.cpp`) can verify an Ed25519-signed update notice
natively, without depending on the Rust core being linked in (which the CMake build treats as
optional). Used by the automatic update-verification flow — see `verify_update_signature_native`
in `cpp/src/main.cpp`.
