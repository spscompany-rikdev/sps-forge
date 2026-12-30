# SPS Forge v1.0

SPS Forge is a cross-platform AI workspace designed around a **Zig + Rust + C++20** security-hardened core and a full-SVG multi-profile interface. It runs cleanly on **Windows, Linux, and macOS** while keeping all user data isolated and never touching host files unless you explicitly upload them to chat.

## Architecture

- **`zig/forge_guard.zig` (`zig/build.zig`)**: Zero-allocation security guard checking destructive commands, path traversal attempts, and OOM thresholds, complete with Zig unit tests.
- **`rust/sps_forge_core/`**: Rust core library defining permission modes (`Manual`, `Safe Auto`, `Full Auto`), command decision logic, OOM status reporting, OS sandbox backend selection, update notice parsing, and C ABI exports with Rust unit tests.
- **`cpp/src/main.cpp` (`CMakeLists.txt`)**: Lightweight C++20 loopback HTTP host (`127.0.0.1`), OS RAM probe, sandbox command runner, OS background toast notifications, and multi-profile instance spawner.
- **`ui/`**: Full custom SVG interface featuring the original forged **S** + anvil spark logo (`ui/assets/logo.svg`), dark/light theming, welcome animations, profile picker, mode picker card, hover-reveal mode switcher, live sandbox runner, Goose-style extension manager, voice & lyrics studio, and settings panel.
- **`skills/`**: Built-in skill definitions (`coder.md`, `security_audit.md`, `voice_lyrics.md`) plus support for creating custom skills.
- **`tools/gen_update_key.py`**: Local Python script that generates an Ed25519 keypair for signed auto-updates.

## Key Features

- **Multi-Profile Picker**: Run isolated profiles (separate chats, skills, extensions, and settings) and launch additional SPS Forge windows to open another profile at the same time.
- **6 Modes**: `Chat`, `Agent`, `Think`, `Special`, `Do Live`, and `Voice` (commands & lyrics studio with configurable model folders).
- **Hover-Reveal Mode Switcher**: Point at the mode zone to reveal the quick-switch dropdown.
- **3-Tier Permission System**: `Manual` (prompt for everything), `Safe Auto` (auto-run safe read-only commands, prompt for the rest), and `Full Auto` (still hard-blocks destructive host deletes).
- **Zero-Auto-Touch File Security**: The AI never reads or modifies your host files unless you explicitly upload them to the chat. Generated outputs appear as downloadable file cards.
- **Local & Remote AI Engines**: Settings include install/update controls for `llama.cpp` and `audio.cpp`, plus connections to **Ollama** and custom OpenAI-compatible servers.
- **OOM Watchdog**: Fully Auto vs. Custom settings (model size, context length) backed by a watchdog that stops/warns before out-of-memory conditions with side slide-in notifications and OS background notifications.
- **Chat History & Extensions**: Search, pin, delete, or clear chat history; toggle built-in tools and custom Goose-style extensions under **What AI Can Do**.

## OS Sandbox Behavior

SPS Forge enforces strict isolation where supported by each operating system and cleanly skips unsupported kernel features instead of failing to build:

| OS | Sandbox Backend | Notes |
| --- | --- | --- |
| **Linux** | `bubblewrap` (`bwrap`) / isolated workspace fallback | Uses Linux namespaces when `bwrap` is installed; otherwise falls back to an isolated per-profile workspace directory. |
| **Windows** | Isolated per-profile workspace directory | Avoids Linux-only namespace APIs; enforces command guard and path traversal checks. |
| **macOS** | Isolated per-profile workspace directory | Avoids Linux-only namespace APIs; enforces command guard and path traversal checks. |

## Building Locally

### Prerequisites
- Rust toolchain (`cargo` / `rustc`)
- Zig `0.14.0`
- CMake `3.18+` and a C++20 compiler (MSVC on Windows, GCC/Clang on Linux/macOS)

### Commands

```bash
# 1. Test and build the Rust core
cargo test --manifest-path rust/sps_forge_core/Cargo.toml
cargo build --release --manifest-path rust/sps_forge_core/Cargo.toml

# 2. Test and build the Zig security guard
cd zig
zig build test
zig build -Doptimize=ReleaseSafe
cd ..

# 3. Build and install the C++20 host
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release
cmake --build build --config Release
cmake --install build --prefix dist/SPS_Forge
```

## GitHub Actions CI

`.github/workflows/build.yml` runs automatically on pushes and pull requests to `main` (and via manual `workflow_dispatch`):

1. **`test-and-check`**: Runs Rust tests, Zig tests, Python syntax check (`tools/gen_update_key.py`), and UI JS syntax check (`ui/assets/app.js`).
2. **`build` matrix**: Compiles and packages release archives for:
   - `windows-latest` → `SPS_Forge_windows-x64.zip`
   - `ubuntu-latest` → `SPS_Forge_linux-x64.tar.gz`
   - `macos-latest` → `SPS_Forge_macos-arm64.tar.gz`

## Signed Auto-Updates

Generate your own Ed25519 keypair locally and add the private key to GitHub Actions Secrets. See [`docs/SECRETS.md`](docs/SECRETS.md) for exact step-by-step instructions.

## License & Security Notes

- Never commit `sps_forge_keys/`, `*.pem`, `*.key`, or `*.jks` files to Git (already excluded in `.gitignore`).
- Keep your SPS Forge repository separate from SPS Browser.

## License, Privacy & Terms
- **Open-Source License**: [Apache License 2.0](LICENSE) — Copyright 2026 SPS Company.
- **Third-Party Notices**: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (`eframe`/`egui`, `tauri`, `serde`, optional `llama.cpp`, `whisper.cpp`, `audio.cpp`, Alpine Linux, and user-chosen AI models).
- **Privacy Policy**: [PRIVACY.md](PRIVACY.md) (local-first, zero telemetry).
- **Terms & Disclaimer**: [TERMS.md](TERMS.md) (provided "AS IS" — SPS Company is not liable for AI outputs, external models, or user-approved automation).
- **Repository**: `https://github.com/spscompany-rikdev/sps-forge`
