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
    "del /s /q",
    "rmdir /s /q",
    "remove-item -recurse -force",
    "format c:",
    "mkfs.",
    "dd if=",
    "sudo ",
    "doas ",
    "pkexec ",
    "reg delete",
    "diskpart",
    "bcdedit",
    "vssadmin delete",
    "shutdown ",
    "reboot",
    ":(){ :|:& };:",
];

const SAFE_READ_PREFIXES: &[&str] = &[
    "ls", "dir", "pwd", "echo", "cat ", "head ", "tail ", "wc ", "grep ", "rg ",
    "find ", "which ", "where ", "whoami", "uname", "node --version", "python --version",
    "python3 --version", "rustc --version", "cargo --version", "zig version", "cmake --version",
    "git status", "git diff", "git log", "git branch",
];

pub fn classify_command(cmd: &str, mode: PermissionMode) -> CommandDecision {
    let low = cmd.trim().to_ascii_lowercase();
    if low.is_empty() {
        return CommandDecision::Block;
    }
    for pat in HARD_BLOCK_PATTERNS {
        if low.contains(pat) {
            return CommandDecision::Block;
        }
    }
    // Never allow deleting files outside the sandbox in any mode
    if (low.starts_with("rm ") || low.starts_with("del ") || low.contains("remove-item"))
        && (low.contains("..") || low.contains(":\\") || low.contains(" /"))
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
pub fn parse_update_notice(text: &str) -> Option<(String, String, String)> {
    let mut version = String::new();
    let mut url = String::new();
    let mut sha256 = String::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("version=") {
            version = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("url=") {
            url = v.trim().to_string();
        } else if let Some(v) = l.strip_prefix("sha256=") {
            sha256 = v.trim().to_string();
        }
    }
    if version.is_empty() || !url.starts_with("https://") || sha256.len() != 64 {
        return None;
    }
    Some((version, url, sha256))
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
}
