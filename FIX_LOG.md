# SPS Forge Fix Log

## tools/setup_linux_sandbox.py
- BUG (security): downloaded Alpine base image was never checksum-verified against anything trusted (computed hash of whatever it downloaded, then "trusted" it). Fixed: fetch official Alpine SHA256SUMS over HTTPS and verify before installing; refuse install if unverifiable or mismatched.
- BUG (logic): --repair claimed to "refresh" but never re-downloaded; also never actually re-verified an existing image's hash. Fixed: --repair now re-checks the on-disk hash and re-downloads on mismatch/missing; added --force flag.
- minor: removed unused `sys` import.

## zig/forge_guard.zig
- BUG (security): commands longer than the 4096-byte scan buffer were silently truncated before pattern matching -> a blocked pattern positioned past byte 4096 would bypass detection entirely. Fixed: oversized commands are now blocked outright (fail-safe).
- BUG (security): blocklist used exact-spacing substring matches, bypassable via "rm     -rf   /" or "rm -fr /" (swapped flags) or long-form flags. Fixed: normalize whitespace before matching; added flag-order variants and several more dangerous patterns (wipefs, shred, chmod 000 /, raw disk writes, etc).
- Added tests for both fixes.

## rust/sps_forge_core/Cargo.toml + src/lib.rs
- BUG: Cargo.toml declared GPL-3.0-only while the repo's actual LICENSE file is Apache-2.0. Fixed to Apache-2.0.
- BUG (security, duplicate of the Zig issue): same spacing/flag-order bypass existed independently in the Rust blocklist. Fixed with the same whitespace-normalization approach + synced pattern list, with a comment flagging that both copies must be kept in sync.
- BUG (security): the "never delete outside sandbox" check only caught Windows paths written with a backslash (":\\"), so "del C:file.txt" (drive letter, no backslash) could be auto-allowed in Full Auto mode. Fixed with a proper tokenizing path-safety check.
- BUG (security, missing feature): README/tools advertise Ed25519-"signed" auto-updates, but no code anywhere actually verified a signature — parse_update_notice only checked a SHA-256 hash (stops corruption, not a forged update) and was not even wired into the C ABI for the C++/native-gui hosts to call. Added real Ed25519 verification (`verify_update_signature`, optional `signed-updates` Cargo feature to keep the default build dependency-free per the project's stated goal) + a `sps_forge_verify_update` C export, fails closed if the feature isn't enabled.
- Added tests for all of the above, including a tamper-detection round-trip test for the new signature verification.


## native-gui/src/main.rs
- BUG (security, significant): the AI agent's own tool-execution path (`tool_sandbox_run_sync`, used for every "sandbox_run"/"run"/"bash"/"shell"/"sandbox_pkg" tool call the AI makes autonomously) was gated by a separate, much weaker hand-rolled blocklist (`is_dangerous_sandbox_cmd`) missing sudo/doas/pkexec, "rm -rf ~", "rm -rf *", chmod/chown, reg delete, diskpart, bcdedit, vssadmin, net user, etc. — meaning the AI's own autonomous commands were checked less carefully than a command a human typed directly into the sandbox box. Fixed by routing through the shared `classify_command` policy engine instead, with the one legitimate hardcoded internal cleanup call (container-internal tmp/cache wipe) explicitly exempted and documented, since it would otherwise false-positive against the (correct) "never rm -rf an absolute path" rule.
- Verified: path-safety checks for AI file tools (`resolve_safe_tool_path`) and the Linux bwrap sandbox invocation in this file were already correctly scoped (minimal binds, not whole-host) — used as the reference when fixing cpp/src/main.cpp's sandbox, which was not.

## ui/ (web front-end) — bug fixes + features
- BUG (parity): native app has a 4th mode ("Special" / PRO, for deep code audits), but the web UI's mode selector never exposed it. Added.
- Added: real click/double-click/right-click/scroll handling directly on the Do Live stage, so the cursor, ripple, and context-menu animations respond to actual user clicks in real time — not only the scripted demo (this is the "can see the screen in real time" / "perfect left or right clicks" request).
- Added: animated progress bar + pulsing "live" status dot for Do Live, capped timeline history (previously unbounded DOM growth on a long session), and proper hover-state cleanup when Do Live is stopped mid-step (previously could leave a button stuck in its "hovered" highlight).
- Rebuilt the Voice & Lyrics Studio into a real chunked pipeline: detects a local Ollama server (127.0.0.1:11434) and, when present, generates each song section (intro/verse/chorus/bridge/outro, up to 14 parts) one small call at a time; falls back to an offline, topic-aware template writer (previous version just appended the raw topic text once at the very end — every song was otherwise generic filler) when no local model is reachable. Parts are merged into one structured lyric sheet with an estimated duration that reaches 5+ minutes on the "long" setting, played back part-by-part through the browser's speech synthesis, with a new lightweight Web Audio synthesized backing pad underneath (a handful of looping oscillator chords — a real, working, negligible-CPU instrumental bed, not a recording or an ML model).

## Round 2 — Low-RAM focus (leave memory for the local LLM)

### cpp/src/main.cpp
- NEW: sandboxed commands now run under `ulimit -v 3 GB` (previously uncapped) — a runaway or mistaken command can no longer consume memory without bound and starve the LLM sharing the machine.

### native-gui/src/main.rs
- BUG (significant, RAM): `stream_cmd_output` used `Command::output()`, which buffers a child process's *entire* stdout+stderr in memory before any display cap is applied — a command producing gigabytes of output could spike RSS long before the existing 200/80-line cap ever mattered. Rewritten to read both streams incrementally with a 256KB-per-stream cap enforced as bytes arrive, not after the fact.
  - While fixing this, caught and fixed a subtler bug in my own first draft: reading stdout then stderr sequentially can deadlock a real child process (if it fills the pipe you haven't started reading yet while you're blocked reading the other one). Fixed by reading stderr on its own thread concurrently with stdout, same as `Command::output()` did internally.
- NEW: same `ulimit -v 3GB` memory guard added to native-gui's own (separate) bwrap/WSL/macOS-seatbelt command execution paths — applied only to the POSIX-shell branches, explicitly NOT to the plain Windows `cmd /C` fallback (no `ulimit` there; would have broken every command on that path).
- BUG (RAM, long-session leak): `self.messages` (active chat) and `self.sessions` (saved chat history) both grew without any cap for the lifetime of the app — exactly the kind of long agent session this app is built for. Added `trim_message_history()`, called once per frame, capping active messages by count (300) and total characters (~2MB), and capping retained saved sessions (40, unpinned ones dropped first, oldest first).
- BUG (CPU/RAM churn): two spots called `ctx.request_repaint()` with no delay — a decorative glow-cursor trail (continuous redraw at max rate for as long as the mouse hovers the window) and the welcome-screen fade-in. Both throttled to a capped frame rate (`request_repaint_after`), and the glow cursor now skips repainting entirely once it's visually caught up to the pointer instead of redrawing an idle, non-moving cursor forever.
- Added `[profile.release]` to native-gui/Cargo.toml and desktop/src-tauri/Cargo.toml (previously unset, so cargo's defaults applied): opt-level "s", LTO, single codegen unit, stripped symbols, panic=abort — smaller, leaner binaries since this app's job is mostly UI/IO while an external LLM does the heavy lifting.

### ui/ (web front-end)
- BUG (RAM, long-session leak): `appendMsg` appended chat bubbles to the DOM forever with no cap. Now trims to the most recent 150 rendered messages.
- NEW: "Low RAM Mode" — `refreshStatus()` already polls free system RAM once at startup; now if free RAM is under ~3GB it's treated as a signal that the LLM needs the headroom more than the UI does, and automatically: skips starting the Web Audio synthesized backing pad (a live AudioContext + several looping oscillators) in Voice Studio, and pauses the continuously-looping decorative CSS animations (wave bars, pulsing tags/dots, timeline entrance animation). Nothing functional is disabled — only the decorative layer. Surfaced in the system status pill so it's not a silent behavior change.

## Round 3 — audio.cpp + llama.cpp verification (user asked directly)

Researched both projects directly rather than relying on guesses:
- **llama.cpp**: the native app already fully supports this (manages its own `llama-server`, lets you pick a `.gguf` model, talks to it over HTTP at `127.0.0.1:8080/v1`). Nothing new needed here — confirmed working as designed. ("mamma.cpp" in the request doesn't exist as a project; treated as llama.cpp.)
- **audio.cpp** (https://github.com/0xShug0/audio.cpp): real, current, ggml-based local engine with genuine CPU-capable TTS and music-generation models. The codebase already *referenced* it (Voice panel description, an "Install audio.cpp" button) but the actual plumbing was wrong:
  - BUG (significant): `find_best_release_asset` mapped every engine name except "llama.cpp" to whisper.cpp's GitHub repo — so clicking "Install audio.cpp" silently downloaded and installed **whisper.cpp** instead (a speech-to-text engine with no TTS or music-generation capability), with no error shown. Fixed with an explicit, exhaustive match (llama.cpp / whisper.cpp / audio.cpp / reject-unknown) instead of a catch-all `else`.
  - BUG: `run_voice_generate_blocking` invoked a guessed CLI interface (`audio-cli`/`acestep-cli`/`whisper-cli` with `-m`/`-p`/`-o` flags) that doesn't match real audio.cpp at all — and its final fallback, `whisper-cli`, is whisper.cpp's speech-**to**-text binary, which cannot generate audio from text in the first place, so that fallback could never have worked even if installed correctly. Replaced with the real interface verified from audio.cpp's own docs: single binary `audiocpp_cli`, `--task tts --model <path> --backend cpu --text <text> --out <file.wav>` (`--backend cpu` forced explicitly for this app's CPU-only target).
  - Added a small release-asset scoring tiebreaker preferring audio.cpp's lighter "portable"/"balance" CPU build variants over "fast", consistent with this project's RAM/CPU-headroom priority.
  - On the web UI side: added real audio.cpp integration to Voice Studio (detection via `/health`, real TTS via `POST /v1/audio/speech`, best-effort real music generation via `POST /v1/tasks/run`, and a "Free audio.cpp RAM" button calling `/v1/tasks/unload_all_models`) — gracefully falling back to the existing browser-speech + synthesized-pad pipeline when audio.cpp isn't running, and respecting Low RAM Mode (skips audio.cpp entirely when free RAM is low, since its models are heavier than the placeholder). One caveat documented in code: the generic `/v1/tasks/run` body schema for music-generation families can vary by installed model/version — verified with confidence for `/health` and `/v1/audio/speech` directly from the server's own docs, but the music-task call is intentionally defensive (silent fallback on any failure) rather than assumed to be exactly right for every model.

## Round 4 — completing the update-key flow (user asked how to generate/set it)
- NEW: `tools/sign_update.py` — the piece that was missing end-to-end. `gen_update_key.py` only ever generated the Ed25519 keypair; nothing produced the actual signed notice (`sig=` line) that `verify_update_signature()` in sps_forge_core expects. This script hashes a release asset, builds the exact canonical message the verifier reconstructs, signs it with your private key, and writes a ready-to-publish notice file.
- NEW: `rust/sps_forge_core/update_pubkey.txt` placeholder — referenced by gen_update_key.py's printed instructions but didn't exist in the repo; now present with clear instructions, safe to commit (public key only).
- IMPORTANT, disclosed honestly in both the script's docstring and docs/index.html: as shipped, neither cpp/src/main.cpp nor native-gui/src/main.rs actually fetch or verify a signed notice automatically — the real update check only compares version tags from the GitHub Releases API and links to the page for manual download. The Ed25519 verification code is correct and ready, but nothing calls it yet; signing a release today is for manual/offline verification (or for wiring into an automatic check later, which I can do on request).
- docs/index.html: fixed a stale "v3.1" label to "v3.2", and updated the update FAQ answer to accurately describe what auto-update actually does today plus the new signing tool, instead of implying full automatic signature verification that doesn't exist yet.

## Round 5 — CI/release pipeline (user asked about tags/releases/macOS)

### .github/workflows/build.yml
- BUG (significant): pushing a `v*` tag built everything, but no job ever actually created a GitHub Release — every job only used `actions/upload-artifact`, which attaches files to the *workflow run* (temporary, not on the Releases page). This silently broke the app's own "Check for Updates" (links to `.../releases/latest`) and the website's "Auto-Update built in" claim: a release would never appear there. Added a `release` job that downloads every build's artifacts and publishes them as a real GitHub Release via `softprops/action-gh-release@v2` whenever a `v*` tag is pushed.
- NEW: added macOS (`macos-latest`) to the main `build` matrix, so the full C++ host + web UI bundle (the main "SPS Forge" app) now builds for macOS too — previously only the separate native-gui app had a macOS CI job. Marked `continue-on-error` so an unexpected macOS-only issue can't block Windows/Linux releases.

### cpp/src/main.cpp
- BUG (significant): `sandbox_backend()` already detected and reported `"macos-seatbelt"` as the active backend on macOS, but `run_sandbox_cmd` never actually had a branch for it — every command on macOS fell through to the generic, completely unsandboxed fallback (same as "no backend available"), identical in practice to running with no sandbox at all, while still claiming to be sandboxed. Added a real `sandbox-exec`-based seatbelt branch (mirroring the profile pattern the native-gui app already implements, so the two don't silently diverge on security posture): writes denied everywhere except the sandbox directory and temp, network denied when the sandbox's network toggle is off.
- Noted in a code comment: `ulimit -v` (the memory guard added in Round 2) is less reliably enforced on macOS than Linux due to how its virtual memory accounting works; the seatbelt profile's file-write containment is the real boundary there.
- Honesty note: I don't have a macOS machine to compile-test this on. Verified the non-Apple branches still compile cleanly on Linux, and exercised the `__APPLE__` branch as far as possible by forcing the macro (it fails only on an unrelated macOS-only header unavailable here, confirming the failure is environmental, not a problem in the new code) — but please build-verify on actual macOS/CI before relying on it.

## Round 6 — fully automatic update signing + verification (user found manual signing "too boring/dangerous")

Closed the loop completely: signing now happens automatically in CI on every release, and
verification now happens automatically in the app with no manual steps on either side.

### Real, compiled, tested verification (not just written — actually built and run here)
- Vendored the verify-only subset of `orlp/ed25519` (zlib license) into `cpp/third_party/ed25519/` — a small, reputable, widely-used public-domain-style C implementation, rather than hand-writing Ed25519 field/curve arithmetic from scratch (far too easy to get subtly, silently wrong in a way that either always passes or always fails verification).
- Wired it into `CMakeLists.txt` (added C language support, new source files, include path) and **actually ran a full `cmake` configure + build** — it compiles and links clean.
- **Generated a real Ed25519 keypair with Python's `cryptography` library, signed a real message, and verified it with the new C++ code — got `VALID`. Tampered with the signed message and re-verified — got `INVALID` as it should.** This is a real, working, tested round-trip, not just code that looks right.

### tools/sign_update.py
- Added `--batch` mode: given a directory of built release assets + the repo + tag, signs every file automatically and writes a matching `<filename>.notice.txt` next to each one. This is what CI now calls — no one runs this by hand anymore for a normal release.

### .github/workflows/build.yml
- The `release` job now: checks out the repo (needed to reach `tools/sign_update.py`), automatically signs every asset in `out/` using the `SPS_FORGE_UPDATE_PRIVATE_KEY` repo secret (private key written to a temp file only inside the ephemeral runner, shredded immediately after use), and publishes the signed notices alongside the binaries — gated so a release still publishes successfully (just unsigned, with a visible warning) if the secret isn't set yet, rather than breaking the whole release.

### cpp/src/main.cpp
- `/api/update/check` now automatically: builds the expected per-platform asset filename (matching the CI naming convention), fetches that asset's `.notice.txt` from the release, parses it, reads the public key shipped next to the binary (`update_pubkey.txt`, installed by CMake), and verifies the signature — all automatically, adding `signatureVerified` (bool) and `verificationNote` (string) to the existing check response. Fixed the stale `"3.1.0"` current-version constant to `"3.2.0"` while in there.
- `CMakeLists.txt` now installs `update_pubkey.txt` next to the binary so this works out of the box for anyone who builds from the repo with the public key already committed.

### docs/index.html
- Updated the update FAQ to accurately describe the new fully-automatic flow instead of the old "you can verify manually if you want to" framing.

**What you still need to do once:** generate the keypair, put the public half in the repo, put the private half in a GitHub secret. Full steps in the chat reply. Everything after that (every future release) is automatic.
