//! SPS Forge core security & runtime policy engine (Rust).
//! Handles permission gating, sandbox command classification, OOM watchdog math,
//! OS capability detection, and update manifest parsing with zero unsafe external assumptions.

use std::ffi::CStr;
use std::os::raw::{c_char, c_int};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionMode {
    /// Ask before every single command or file write.
    Manual,
    /// Auto-run safe read-only / sandbox-local commands; ask for anything else; hard-block destructive ops.
    SafeAuto,
    /// Auto-run non-destructive commands inside the sandbox; still hard-block destructive host deletes.
    FullAuto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandDecision {
    Allow,
    AskUser,
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OomStatus {
    Ok = 0,
    Warning = 1,
    Block = 2,
}

const HARD_BLOCK_PATTERNS: &[&str] = &[
    "rm -rf /",
    "rm -rf ~",
    "rm -rf *",
    "rm -rf .",
    "rm -fr /",
    "rm -fr ~",
    "rm -fr *",
    "rm -r -f /",
    "rm -r -f ~",
    "rm --recursive --force",
    "del /s /q",
    "rmdir /s /q",
    "remove-item -recurse -force",
    "format c:",
    "mkfs.",
    "dd if=",
    "wipefs",
    "shred -",
    "sudo ",
    "sudo;",
    "doas ",
    "doas;",
    "pkexec ",
    "pkexec;",
    "reg delete",
    "diskpart",
    "bcdedit",
    "vssadmin delete",
    "cipher /w:",
    "shutdown ",
    "reboot",
    "chmod -r 777 /",
    "chmod 000 /",
    "> /dev/sda",
    "of=/dev/sd",
    ":(){ :|:& };:",
    ":(){:|:&};:",
];

/// Collapse all whitespace runs to a single space so spacing tricks like
/// "rm     -rf   /" can't dodge the substring blocklist above. This MUST stay
/// in sync with the equivalent normalization in zig/forge_guard.zig — both
/// layers enforce the same policy independently as defense in depth.
fn normalize_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_was_space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !last_was_space && !out.is_empty() {
                out.push(' ');
            }
            last_was_space = true;
        } else {
            out.push(c);
            last_was_space = false;
        }
    }
    out
}

/// Does this command reference a path outside the sandbox (absolute path,
/// drive-letter root, or parent-directory traversal)? Tokenizes instead of
/// doing a single ad-hoc substring check, so "del C:file.txt" (drive letter,
/// no backslash) is caught just like "del C:\Users".
fn contains_out_of_sandbox_path(low: &str) -> bool {
    for raw_tok in low.split_whitespace() {
        let tok = raw_tok.trim_matches(|c| c == '"' || c == '\'');
        if tok.contains("..") {
            return true;
        }
        if tok.starts_with('/') || tok.starts_with('\\') {
            return true;
        }
        let bytes = tok.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return true;
        }
    }
    false
}

const SAFE_READ_PREFIXES: &[&str] = &[
    "ls", "dir", "pwd", "echo", "cat ", "head ", "tail ", "wc ", "grep ", "rg ",
    "find ", "which ", "where ", "whoami", "uname", "node --version", "python --version",
    "python3 --version", "rustc --version", "cargo --version", "zig version", "cmake --version",
    "git status", "git diff", "git log", "git branch",
];

pub fn classify_command(cmd: &str, mode: PermissionMode) -> CommandDecision {
    let trimmed_lower = cmd.trim().to_ascii_lowercase();
    if trimmed_lower.is_empty() {
        return CommandDecision::Block;
    }
    // Reject unreasonably long commands outright rather than risk any fixed-size
    // scan elsewhere (e.g. the Zig guard) silently truncating and missing a pattern.
    if trimmed_lower.len() > 4096 {
        return CommandDecision::Block;
    }
    let low = normalize_whitespace(&trimmed_lower);
    for pat in HARD_BLOCK_PATTERNS {
        if low.contains(pat) {
            return CommandDecision::Block;
        }
    }
    // Never allow deleting files outside the sandbox in any mode
    if (low.starts_with("rm ") || low.starts_with("del ") || low.contains("remove-item"))
        && contains_out_of_sandbox_path(&low)
    {
        return CommandDecision::Block;
    }
    match mode {
        PermissionMode::Manual => CommandDecision::AskUser,
        PermissionMode::SafeAuto => {
            if SAFE_READ_PREFIXES.iter().any(|p| low == p.trim() || low.starts_with(p)) {
                CommandDecision::Allow
            } else {
                CommandDecision::AskUser
            }
        }
        PermissionMode::FullAuto => CommandDecision::Allow,
    }
}

pub fn check_sandbox_relative_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\0') || path.contains("..") {
        return false;
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return false;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    true
}

pub fn oom_watchdog(avail_mb: u64, model_mb: u64, ctx_tokens: u64, reserve_mb: u64) -> OomStatus {
    let kv_mb = (ctx_tokens.saturating_mul(18)) / 100;
    let runtime_mb = 512u64;
    let needed = model_mb.saturating_add(kv_mb).saturating_add(runtime_mb);
    let usable = avail_mb.saturating_sub(reserve_mb);
    if needed >= usable {
        OomStatus::Block
    } else if needed.saturating_mul(5) >= usable.saturating_mul(4) {
        OomStatus::Warning
    } else {
        OomStatus::Ok
    }
}

/// Returns which sandbox isolation backend the current OS supports.
/// Unsupported OS-specific features are cleanly skipped without breaking other platforms.
pub fn os_sandbox_backend() -> &'static str {
    #[cfg(target_os = "linux")]
    { "linux-namespaces-bwrap" }
    #[cfg(target_os = "macos")]
    { "macos-seatbelt-sandbox" }
    #[cfg(target_os = "windows")]
    { "windows-job-object-or-wsl2" }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    { "isolated-workdir-only" }
}

/// Parse a simple key=value signed update notice (SPS_FORGE_UPDATE_*.txt).
/// NOTE: this only checks shape (valid hex length, https scheme) — it does NOT prove the
/// notice came from SPS Company. A SHA-256 hash only guards against corruption in transit;
/// anyone who can get a notice in front of the app can publish a valid-looking one. Callers
/// MUST also call `verify_update_signature` (or the `sps_forge_verify_update` C export) with
/// the `sig=` field and the pinned public key before treating an update as trusted. This was
/// previously unused and unwired anywhere in the app — the auto-updater had no authenticity
/// check at all despite the README advertising "Signed Auto-Updates".
pub fn parse_update_notice(text: &str) -> Option<(String, String, String)> {
    parse_signed_update_notice(text).map(|n| (n.version, n.url, n.sha256))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateNotice {
    pub version: String,
    pub url: String,
    pub sha256: String,
    /// Hex-encoded Ed25519 signature over "version={version}\nurl={url}\nsha256={sha256}",
    /// present only if the notice included a `sig=` line.
    pub sig_hex: Option<String>,
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse a key=value update notice, keeping any `sig=` field for signature verification.
pub fn parse_signed_update_notice(text: &str) -> Option<UpdateNotice> {
    let mut version = String::new();
    let mut url = String::new();
    let mut sha256 = String::new();
    let mut sig_hex: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("version=") {
            version = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("url=") {
            url = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("sha256=") {
            sha256 = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("sig=") {
            sig_hex = Some(v.trim().to_string());
        }
    }
    if version.is_empty() || !url.starts_with("https://") || sha256.len() != 64 || !is_hex(&sha256) {
        return None;
    }
    if let Some(sig) = &sig_hex {
        if sig.len() != 128 || !is_hex(sig) {
            return None; // malformed signature field: reject rather than silently ignore
        }
    }
    Some(UpdateNotice { version, url, sha256, sig_hex })
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for chunk in bytes.chunks(2) {
        let hi = (chunk[0] as char).to_digit(16)?;
        let lo = (chunk[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

/// Cryptographically verify an update notice's Ed25519 signature against the pinned public
/// key (the hex string shipped in `update_pubkey.txt`, generated by `tools/gen_update_key.py`).
/// Returns false for any malformed input — never panics on attacker-controlled data.
#[cfg(feature = "signed-updates")]
pub fn verify_update_signature(notice: &UpdateNotice, pubkey_hex: &str) -> bool {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    let Some(sig_hex) = &notice.sig_hex else { return false };
    let Some(pk_bytes) = hex_decode(pubkey_hex) else { return false };
    let Some(sig_bytes) = hex_decode(sig_hex) else { return false };
    let Ok(pk_arr) = <[u8; 32]>::try_from(pk_bytes.as_slice()) else { return false };
    let Ok(sig_arr) = <[u8; 64]>::try_from(sig_bytes.as_slice()) else { return false };
    let Ok(verifying_key) = VerifyingKey::from_bytes(&pk_arr) else { return false };
    let signature = Signature::from_bytes(&sig_arr);

    let message = format!("version={}\nurl={}\nsha256={}", notice.version, notice.url, notice.sha256);
    verifying_key.verify(message.as_bytes(), &signature).is_ok()
}

// ---- C ABI exports for C++ host ----

#[no_mangle]
pub extern "C" fn sps_forge_classify_cmd(cmd: *const c_char, mode: c_int) -> c_int {
    if cmd.is_null() {
        return 2; // Block
    }
    let s = unsafe { CStr::from_ptr(cmd) }.to_string_lossy();
    let pm = match mode {
        1 => PermissionMode::SafeAuto,
        2 => PermissionMode::FullAuto,
        _ => PermissionMode::Manual,
    };
    match classify_command(&s, pm) {
        CommandDecision::Allow => 0,
        CommandDecision::AskUser => 1,
        CommandDecision::Block => 2,
    }
}

#[no_mangle]
pub extern "C" fn sps_forge_oom_check(avail_mb: u64, model_mb: u64, ctx_tokens: u64, reserve_mb: u64) -> c_int {
    oom_watchdog(avail_mb, model_mb, ctx_tokens, reserve_mb) as c_int
}

/// Computes the highest safe context size (tokens) that fits in available RAM with safety reserve.
/// Returns 0 if even the minimum 512-token context cannot fit safely.
pub fn recommend_safe_ctx(avail_mb: u64, model_mb: u64, reserve_mb: u64) -> u64 {
    let candidates: [u64; 9] = [131072, 65536, 32768, 16384, 8192, 4096, 2048, 1024, 512];
    for ctx in candidates {
        if oom_watchdog(avail_mb, model_mb, ctx, reserve_mb) == OomStatus::Ok {
            return ctx;
        }
    }
    for ctx in candidates {
        if oom_watchdog(avail_mb, model_mb, ctx, reserve_mb) == OomStatus::Warning {
            return ctx;
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn sps_forge_recommend_ctx(avail_mb: u64, model_mb: u64, reserve_mb: u64) -> u64 {
    recommend_safe_ctx(avail_mb, model_mb, reserve_mb)
}

/// C ABI: parse + cryptographically verify an update notice in one call.
/// Returns 1 if and only if the notice is well-formed AND its signature verifies
/// against `pubkey_hex`. Returns 0 for any parse failure, missing signature, or
/// signature mismatch. Never panics on malformed/attacker-controlled input.
/// When built without the `signed-updates` feature this always returns 0, so a
/// build that forgot to enable it fails safe (closed) instead of silently
/// skipping authenticity checks.
#[no_mangle]
pub extern "C" fn sps_forge_verify_update(
    notice_text: *const c_char,
    pubkey_hex: *const c_char,
) -> c_int {
    if notice_text.is_null() || pubkey_hex.is_null() {
        return 0;
    }
    let text = unsafe { CStr::from_ptr(notice_text) }.to_string_lossy();
    let pk = unsafe { CStr::from_ptr(pubkey_hex) }.to_string_lossy();

    #[cfg(feature = "signed-updates")]
    {
        match parse_signed_update_notice(&text) {
            Some(notice) if verify_update_signature(&notice, &pk) => 1,
            _ => 0,
        }
    }
    #[cfg(not(feature = "signed-updates"))]
    {
        let _ = (text, pk);
        0
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_destructive_in_all_modes() {
        for mode in [PermissionMode::Manual, PermissionMode::SafeAuto, PermissionMode::FullAuto] {
            assert_eq!(classify_command("rm -rf /", mode), CommandDecision::Block);
            assert_eq!(classify_command("sudo apt remove x", mode), CommandDecision::Block);
            assert_eq!(classify_command("del /s /q C:\\Users", mode), CommandDecision::Block);
        }
    }

    #[test]
    fn blocks_spacing_and_flag_tricks() {
        assert_eq!(classify_command("rm     -rf    /", PermissionMode::FullAuto), CommandDecision::Block);
        assert_eq!(classify_command("rm -fr ~", PermissionMode::FullAuto), CommandDecision::Block);
    }

    #[test]
    fn blocks_drive_letter_delete_without_backslash() {
        // Drive-letter path with no backslash previously slipped past the old
        // ":\\"-only check and could be auto-allowed in FullAuto.
        assert_eq!(classify_command("del C:file.txt", PermissionMode::FullAuto), CommandDecision::Block);
    }

    #[test]
    fn safe_auto_allows_reads_and_asks_writes() {
        assert_eq!(classify_command("git status", PermissionMode::SafeAuto), CommandDecision::Allow);
        assert_eq!(classify_command("python3 build.py", PermissionMode::SafeAuto), CommandDecision::AskUser);
    }

    #[test]
    fn sandbox_path_guard() {
        assert!(!check_sandbox_relative_path("../etc/passwd"));
        assert!(!check_sandbox_relative_path("C:\\Windows\\win.ini"));
        assert!(check_sandbox_relative_path("src/main.cpp"));
    }

    #[test]
    fn recommends_safe_context() {
        let rec = recommend_safe_ctx(10240, 4400, 1536);
        assert!(rec >= 4096 && rec <= 16384);
        assert_eq!(recommend_safe_ctx(4000, 4400, 1536), 0);
    }

    #[test]
    fn oom_watchdog_states() {
        assert_eq!(oom_watchdog(16000, 4400, 4096, 1500), OomStatus::Ok);
        assert_eq!(oom_watchdog(8000, 4800, 4096, 1024), OomStatus::Warning);
        assert_eq!(oom_watchdog(6000, 5200, 8192, 1500), OomStatus::Block);
    }

    #[test]
    fn update_notice_parser() {
        let txt = "version=1.2.0\nurl=https://github.com/example/repo/releases/download/v1.2.0/app.zip\nsha256=".to_string()
            + &"a".repeat(64);
        assert!(parse_update_notice(&txt).is_some());
        assert!(parse_update_notice("version=1.2.0\nurl=http://insecure\nsha256=bad").is_none());
    }

    #[test]
    fn update_notice_rejects_malformed_signature_field() {
        let txt = format!(
            "version=1.2.0\nurl=https://example.com/app.zip\nsha256={}\nsig=not-hex",
            "a".repeat(64)
        );
        assert!(parse_signed_update_notice(&txt).is_none());
    }

    #[test]
    fn update_notice_rejects_non_hex_sha256() {
        let txt = format!("version=1.2.0\nurl=https://example.com/app.zip\nsha256={}", "z".repeat(64));
        assert!(parse_update_notice(&txt).is_none());
    }

    #[cfg(feature = "signed-updates")]
    #[test]
    fn update_signature_round_trips_and_rejects_tampering() {
        use ed25519_dalek::{Signer, SigningKey};
        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let verifying_key = signing_key.verifying_key();
        let pubkey_hex = verifying_key.to_bytes().iter().map(|b| format!("{:02x}", b)).collect::<String>();

        let version = "1.2.0";
        let url = "https://example.com/app.zip";
        let sha256 = "a".repeat(64);
        let message = format!("version={}\nurl={}\nsha256={}", version, url, sha256);
        let sig = signing_key.sign(message.as_bytes());
        let sig_hex = sig.to_bytes().iter().map(|b| format!("{:02x}", b)).collect::<String>();

        let notice_text = format!("version={}\nurl={}\nsha256={}\nsig={}", version, url, sha256, sig_hex);
        let notice = parse_signed_update_notice(&notice_text).expect("should parse");
        assert!(verify_update_signature(&notice, &pubkey_hex));

        // Tamper with the URL after signing: must fail verification.
        let mut tampered = notice.clone();
        tampered.url = "https://evil.example.com/app.zip".to_string();
        assert!(!verify_update_signature(&tampered, &pubkey_hex));
    }
}
