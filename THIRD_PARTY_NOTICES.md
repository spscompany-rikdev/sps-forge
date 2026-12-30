# Third-Party Notices & Licenses

SPS Forge (`https://github.com/spscompany-rikdev/sps-forge`) is licensed under the **Apache License 2.0**. The components, crates, and optional external tools listed below retain their own respective licenses.

## Core & Desktop Dependencies
| Component | License | Role |
| --- | --- | --- |
| `eframe` / `egui` | MIT OR Apache-2.0 | Pure native GPU desktop GUI (`native-gui/`) |
| `tauri` / `tauri-build` | MIT OR Apache-2.0 | Optional Tauri v2 desktop wrapper (`desktop/`) |
| `serde` / `serde_json` | MIT OR Apache-2.0 | Serialization inside Rust crates |
| Rust standard library | MIT OR Apache-2.0 | Core runtime |
| Zig standard library | MIT | Low-level security guard (`zig/`) |

## Optional External Engines (Downloaded / Installed Separately by User)
These tools are **not** authored by SPS Company and are governed strictly by their upstream licenses:

- **`llama.cpp`** — MIT License (`https://github.com/ggml-org/llama.cpp`)
- **`whisper.cpp`** — MIT License (`https://github.com/ggml-org/whisper.cpp`)
- **`audio.cpp` / `acestep.cpp`** — Refer to each upstream repository's `LICENSE` file before redistributing binaries.
- **Ollama** — MIT License (external local server when connected by user)
- **Alpine Linux minirootfs** — Mixed open-source licenses (MIT, BSD, GPL, LGPL, Apache, etc.). Downloaded separately via `tools/setup_linux_sandbox.py` and not bundled inside the source repository.

## AI Model Weights
AI model weights (such as Llama, Gemma, Qwen, Whisper, or ACE-Step models) are **not owned or distributed by SPS Company**. Every user is solely responsible for reading and complying with the specific license and acceptable-use terms of any model they download and run.
