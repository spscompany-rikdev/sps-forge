//! SPS Forge low-level security guard written in Zig (zero heap allocations).
//! Exports C ABI functions used by C++ / Rust host to enforce sandbox boundaries
//! and classify commands before execution across Windows, Linux, and macOS.

const std = @import("std");

/// Check if a command string contains destructive deletion or privilege-escalation patterns.
/// Returns 1 if blocked/dangerous, 0 if not obviously destructive.
export fn forge_is_destructive_cmd(ptr: [*]const u8, len: usize) callconv(.c) c_int {
    if (len == 0) return 0;
    const raw = ptr[0..len];

    var buf: [4096]u8 = undefined;
    // Fail SAFE, not silent: a command longer than our scan buffer must never be
    // truncated-then-approved, since a blocked pattern could sit past the cut point.
    // Treat anything oversized as destructive/blocked rather than risk a bypass.
    if (raw.len > buf.len) return 1;
    const n = raw.len;

    // Normalize case and collapse runs of whitespace to a single space, so spacing
    // tricks like "rm    -rf   /" or tabs can't slip past single-space patterns.
    var out_i: usize = 0;
    var last_was_space = false;
    for (0..n) |i| {
        const c = std.ascii.toLower(raw[i]);
        const is_space = (c == ' ' or c == '\t' or c == '\n' or c == '\r');
        if (is_space) {
            if (!last_was_space and out_i > 0) {
                buf[out_i] = ' ';
                out_i += 1;
            }
            last_was_space = true;
        } else {
            buf[out_i] = c;
            out_i += 1;
            last_was_space = false;
        }
    }
    const s = buf[0..out_i];

    const blocked_patterns = [_][]const u8{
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
        "shutdown ",
        "reboot",
        "reg delete",
        "chmod -r 777 /",
        "chmod 000 /",
        ":(){ :|:& };:",
        ":(){:|:&};:",
        "sudo ",
        "sudo;",
        "doas ",
        "doas;",
        "pkexec ",
        "pkexec;",
        "net user ",
        "diskpart",
        "bcdedit",
        "vssadmin delete",
        "cipher /w:",
        "> /dev/sda",
        "of=/dev/sd",
    };

    for (blocked_patterns) |pat| {
        if (std.mem.indexOf(u8, s, pat) != null) return 1;
    }
    return 0;
}

/// Check if a relative or absolute path tries to escape the sandbox using traversal segments.
/// Returns 1 if unsafe, 0 if safe inside sandbox.
export fn forge_is_path_unsafe(ptr: [*]const u8, len: usize) callconv(.c) c_int {
    if (len == 0) return 1;
    const p = ptr[0..len];
    if (std.mem.indexOfScalar(u8, p, 0) != null) return 1;
    if (std.mem.indexOf(u8, p, "..") != null) return 1;
    // Reject Windows drive roots and Unix roots when expecting sandbox-relative path
    if (p[0] == '/' or p[0] == '\\') return 1;
    if (p.len >= 2 and std.ascii.isAlphabetic(p[0]) and p[1] == ':') return 1;
    return 0;
}

/// Estimate whether loading a model of `model_mb` plus `ctx_tokens` risks OOM given `avail_mb`.
/// Returns:
///   0 = OK
///   1 = Warning (tight RAM headroom, < 20% left)
///   2 = Stop / Block (predicted OOM)
export fn forge_oom_check(avail_mb: u64, model_mb: u64, ctx_tokens: u64, safety_reserve_mb: u64) callconv(.c) c_int {
    // Conservative KV cache + runtime overhead estimate (~0.18 MB per context token for 7B-9B Q4 models)
    const kv_mb: u64 = (ctx_tokens * 18) / 100;
    const runtime_mb: u64 = 512;
    const needed: u64 = model_mb + kv_mb + runtime_mb;
    const usable: u64 = if (avail_mb > safety_reserve_mb) avail_mb - safety_reserve_mb else 0;
    if (needed >= usable) return 2;
    if (needed * 5 >= usable * 4) return 1;
    return 0;
}

test "destructive command detection" {
    const bad = "rm -rf /important";
    try std.testing.expectEqual(@as(c_int, 1), forge_is_destructive_cmd(bad.ptr, bad.len));
    const good = "ls -la src/";
    try std.testing.expectEqual(@as(c_int, 0), forge_is_destructive_cmd(good.ptr, good.len));
}

test "destructive command detection resists spacing tricks" {
    const spaced = "rm     -rf    /";
    try std.testing.expectEqual(@as(c_int, 1), forge_is_destructive_cmd(spaced.ptr, spaced.len));
    const reversed_flags = "rm -fr ~";
    try std.testing.expectEqual(@as(c_int, 1), forge_is_destructive_cmd(reversed_flags.ptr, reversed_flags.len));
}

test "oversized command is blocked instead of silently truncated" {
    // A command longer than the internal scan buffer must fail safe (blocked),
    // never be silently cut and approved.
    var huge: [5000]u8 = undefined;
    for (0..huge.len) |i| huge[i] = 'a';
    try std.testing.expectEqual(@as(c_int, 1), forge_is_destructive_cmd(&huge, huge.len));
}

test "path traversal guard" {
    const bad = "../secret.txt";
    try std.testing.expectEqual(@as(c_int, 1), forge_is_path_unsafe(bad.ptr, bad.len));
    const abs_win = "C:\\Windows\\System32";
    try std.testing.expectEqual(@as(c_int, 1), forge_is_path_unsafe(abs_win.ptr, abs_win.len));
    const good = "projects/demo/main.rs";
    try std.testing.expectEqual(@as(c_int, 0), forge_is_path_unsafe(good.ptr, good.len));
}

test "oom watchdog check" {
    try std.testing.expectEqual(@as(c_int, 2), forge_oom_check(6000, 5200, 8192, 1500));
    try std.testing.expectEqual(@as(c_int, 1), forge_oom_check(8000, 4800, 4096, 1024));
    try std.testing.expectEqual(@as(c_int, 0), forge_oom_check(14000, 4400, 4096, 1500));
}
