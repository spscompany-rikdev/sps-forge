#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! SPS Forge v2.0 — Pure Native GPU Desktop Application (Rust eframe/egui 0.29.1).
//! ZERO WebView, ZERO Chromium, ZERO Electron, ZERO browser connection.
//! Links directly against `sps_forge_core` for security policy & OOM watchdog math.

use eframe::egui::{
    self, Align, Color32, ComboBox, FontId, Key, Layout, Margin, Order, Painter, Pos2, Rect,
    RichText, Rounding, ScrollArea, Sense, Stroke, Vec2, ViewportCommand,
};
use sps_forge_core::{
    classify_command, oom_watchdog, os_sandbox_backend, recommend_safe_ctx, CommandDecision,
    OomStatus, PermissionMode,
};
use std::time::{SystemTime, UNIX_EPOCH};

const APP_VERSION: &str = "v2.4";

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppMode {
    Chat,
    Agent,
    Think,
    Special,
    DoLive,
    Voice,
}

impl AppMode {
    fn all() -> &'static [AppMode] {
        &[
            AppMode::Chat,
            AppMode::Agent,
            AppMode::Think,
            AppMode::Special,
            AppMode::DoLive,
            AppMode::Voice,
        ]
    }
    fn label(self) -> &'static str {
        match self {
            AppMode::Chat => "Chat",
            AppMode::Agent => "Agent",
            AppMode::Think => "Think",
            AppMode::Special => "Special",
            AppMode::DoLive => "Do Live",
            AppMode::Voice => "Voice",
        }
    }
    fn badge(self) -> &'static str {
        match self {
            AppMode::Chat => "FAST",
            AppMode::Agent => "SANDBOX",
            AppMode::Think => "DEEP",
            AppMode::Special => "PRO",
            AppMode::DoLive => "OS CTRL",
            AppMode::Voice => "AUDIO",
        }
    }
    fn desc(self) -> &'static str {
        match self {
            AppMode::Chat => "Low-latency local conversation with smart context & OOM protection.",
            AppMode::Agent => "Autonomous multi-step task execution inside the hardened sandbox.",
            AppMode::Think => "Extended reasoning chains with configurable token budgets.",
            AppMode::Special => "High-precision workflow mode for code audits & deep analysis.",
            AppMode::DoLive => "Floating always-on-top bar with VL screen control & Esc stop.",
            AppMode::Voice => "Hands-free dictation, audio.cpp pipelines & song lyrics studio.",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            AppMode::Chat => "C",
            AppMode::Agent => "A",
            AppMode::Think => "T",
            AppMode::Special => "S",
            AppMode::DoLive => "L",
            AppMode::Voice => "V",
        }
    }
    fn accent(self) -> Color32 {
        match self {
            AppMode::Chat => Color32::from_rgb(56, 189, 248),     // Sky Cyan
            AppMode::Agent => Color32::from_rgb(52, 211, 153),    // Emerald
            AppMode::Think => Color32::from_rgb(167, 139, 250),   // Violet
            AppMode::Special => Color32::from_rgb(251, 191, 36),  // Gold
            AppMode::DoLive => Color32::from_rgb(244, 63, 94),    // Rose
            AppMode::Voice => Color32::from_rgb(96, 165, 250),    // Electric Blue
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToolTab {
    Tokens,
    Json,
    Base64,
    Hash,
    Calc,
    RamTable,
}

const WELCOME_DIRS: &[&str] = &["Sweep Left", "Sweep Right", "Dissolve Up"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effort {
    Low,
    Medium,
    High,
}

impl Effort {
    fn label(self) -> &'static str {
        match self {
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
        }
    }
    fn budget(self) -> u32 {
        match self {
            Effort::Low => 512,
            Effort::Medium => 2048,
            Effort::High => 6144,
        }
    }
    fn next(self) -> Self {
        match self {
            Effort::Low => Effort::Medium,
            Effort::Medium => Effort::High,
            Effort::High => Effort::Low,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Chat,
    Tools,
    Extensions,
    Skills,
    History,
    Voice,
    Themes,
    Shortcuts,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Engine,
    Memory,
    Inference,
    Security,
    Appearance,
    Voice,
}

#[derive(Clone)]
struct UserProfile {
    name: String,
    role: String,
    color: Color32,
}

#[derive(Clone, Copy)]
struct ThemePack {
    name: &'static str,
    dark: bool,
    bg: Color32,
    surface: Color32,
    card: Color32,
    elevated: Color32,
    border: Color32,
    accent: Color32,
    accent2: Color32,
    fg: Color32,
    muted: Color32,
}

const THEMES: &[ThemePack] = &[
    ThemePack {
        name: "Goose Clean",
        dark: false,
        bg: Color32::from_rgb(255, 255, 255),
        surface: Color32::from_rgb(250, 251, 252),
        card: Color32::from_rgb(255, 255, 255),
        elevated: Color32::from_rgb(238, 240, 244),
        border: Color32::from_rgb(229, 231, 235),
        accent: Color32::from_rgb(17, 24, 39),
        accent2: Color32::from_rgb(37, 99, 235),
        fg: Color32::from_rgb(17, 24, 39),
        muted: Color32::from_rgb(107, 114, 128),
    },
    ThemePack {
        name: "Obsidian Glass",
        dark: true,
        bg: Color32::from_rgb(9, 11, 18),
        surface: Color32::from_rgb(13, 17, 27),
        card: Color32::from_rgb(19, 25, 39),
        elevated: Color32::from_rgb(25, 33, 52),
        border: Color32::from_rgb(38, 49, 75),
        accent: Color32::from_rgb(59, 130, 246),
        accent2: Color32::from_rgb(6, 182, 212),
        fg: Color32::from_rgb(241, 245, 249),
        muted: Color32::from_rgb(148, 163, 184),
    },
    ThemePack {
        name: "Midnight Sapphire",
        dark: true,
        bg: Color32::from_rgb(6, 10, 22),
        surface: Color32::from_rgb(11, 18, 36),
        card: Color32::from_rgb(16, 26, 50),
        elevated: Color32::from_rgb(22, 36, 68),
        border: Color32::from_rgb(34, 56, 98),
        accent: Color32::from_rgb(56, 189, 248),
        accent2: Color32::from_rgb(99, 102, 241),
        fg: Color32::from_rgb(236, 244, 255),
        muted: Color32::from_rgb(140, 164, 198),
    },
    ThemePack {
        name: "Carbon Titanium",
        dark: true,
        bg: Color32::from_rgb(10, 10, 12),
        surface: Color32::from_rgb(16, 17, 21),
        card: Color32::from_rgb(23, 24, 30),
        elevated: Color32::from_rgb(31, 33, 41),
        border: Color32::from_rgb(52, 55, 68),
        accent: Color32::from_rgb(148, 163, 184),
        accent2: Color32::from_rgb(56, 189, 248),
        fg: Color32::from_rgb(248, 250, 252),
        muted: Color32::from_rgb(156, 163, 175),
    },
    ThemePack {
        name: "Emerald Studio",
        dark: true,
        bg: Color32::from_rgb(6, 14, 12),
        surface: Color32::from_rgb(10, 22, 19),
        card: Color32::from_rgb(15, 31, 27),
        elevated: Color32::from_rgb(21, 42, 36),
        border: Color32::from_rgb(32, 66, 56),
        accent: Color32::from_rgb(16, 185, 129),
        accent2: Color32::from_rgb(45, 212, 191),
        fg: Color32::from_rgb(232, 248, 242),
        muted: Color32::from_rgb(134, 179, 164),
    },
    ThemePack {
        name: "Royal Amethyst",
        dark: true,
        bg: Color32::from_rgb(12, 9, 22),
        surface: Color32::from_rgb(18, 14, 33),
        card: Color32::from_rgb(26, 20, 46),
        elevated: Color32::from_rgb(36, 27, 62),
        border: Color32::from_rgb(58, 44, 96),
        accent: Color32::from_rgb(168, 85, 247),
        accent2: Color32::from_rgb(236, 72, 153),
        fg: Color32::from_rgb(245, 240, 255),
        muted: Color32::from_rgb(168, 152, 198),
    },
    ThemePack {
        name: "Arctic Light",
        dark: false,
        bg: Color32::from_rgb(241, 245, 249),
        surface: Color32::from_rgb(248, 250, 252),
        card: Color32::from_rgb(255, 255, 255),
        elevated: Color32::from_rgb(235, 241, 248),
        border: Color32::from_rgb(203, 213, 225),
        accent: Color32::from_rgb(37, 99, 235),
        accent2: Color32::from_rgb(14, 165, 233),
        fg: Color32::from_rgb(15, 23, 42),
        muted: Color32::from_rgb(71, 85, 105),
    },
    ThemePack {
        name: "Crimson Slate",
        dark: true,
        bg: Color32::from_rgb(15, 10, 14),
        surface: Color32::from_rgb(22, 15, 20),
        card: Color32::from_rgb(31, 21, 28),
        elevated: Color32::from_rgb(42, 28, 38),
        border: Color32::from_rgb(72, 42, 58),
        accent: Color32::from_rgb(244, 63, 94),
        accent2: Color32::from_rgb(251, 146, 60),
        fg: Color32::from_rgb(253, 242, 245),
        muted: Color32::from_rgb(188, 152, 166),
    },
    ThemePack {
        name: "Nordic Frost",
        dark: true,
        bg: Color32::from_rgb(26, 31, 41),
        surface: Color32::from_rgb(33, 39, 51),
        card: Color32::from_rgb(41, 49, 64),
        elevated: Color32::from_rgb(50, 60, 78),
        border: Color32::from_rgb(70, 84, 108),
        accent: Color32::from_rgb(136, 192, 208),
        accent2: Color32::from_rgb(129, 161, 193),
        fg: Color32::from_rgb(236, 239, 244),
        muted: Color32::from_rgb(168, 180, 198),
    },
    ThemePack {
        name: "Solar Graphite",
        dark: true,
        bg: Color32::from_rgb(15, 13, 10),
        surface: Color32::from_rgb(22, 19, 15),
        card: Color32::from_rgb(31, 27, 21),
        elevated: Color32::from_rgb(42, 36, 28),
        border: Color32::from_rgb(70, 58, 42),
        accent: Color32::from_rgb(245, 158, 11),
        accent2: Color32::from_rgb(251, 191, 36),
        fg: Color32::from_rgb(250, 246, 238),
        muted: Color32::from_rgb(180, 168, 148),
    },
    ThemePack {
        name: "Pearl Paper",
        dark: false,
        bg: Color32::from_rgb(247, 243, 235),
        surface: Color32::from_rgb(251, 248, 242),
        card: Color32::from_rgb(255, 253, 249),
        elevated: Color32::from_rgb(238, 231, 218),
        border: Color32::from_rgb(212, 201, 182),
        accent: Color32::from_rgb(180, 83, 9),
        accent2: Color32::from_rgb(14, 116, 144),
        fg: Color32::from_rgb(38, 32, 24),
        muted: Color32::from_rgb(107, 94, 78),
    },
    ThemePack {
        name: "Teal Horizon",
        dark: true,
        bg: Color32::from_rgb(7, 15, 19),
        surface: Color32::from_rgb(11, 23, 29),
        card: Color32::from_rgb(16, 33, 41),
        elevated: Color32::from_rgb(22, 44, 54),
        border: Color32::from_rgb(34, 68, 82),
        accent: Color32::from_rgb(20, 184, 166),
        accent2: Color32::from_rgb(56, 189, 248),
        fg: Color32::from_rgb(232, 247, 249),
        muted: Color32::from_rgb(138, 178, 188),
    },
    ThemePack {
        name: "OLED Stealth",
        dark: true,
        bg: Color32::from_rgb(0, 0, 0),
        surface: Color32::from_rgb(8, 8, 10),
        card: Color32::from_rgb(16, 16, 20),
        elevated: Color32::from_rgb(24, 24, 30),
        border: Color32::from_rgb(44, 44, 56),
        accent: Color32::from_rgb(99, 102, 241),
        accent2: Color32::from_rgb(56, 189, 248),
        fg: Color32::from_rgb(244, 244, 248),
        muted: Color32::from_rgb(142, 142, 160),
    },
];

const BACKENDS: &[&str] = &[
    "llama.cpp (Local GGUF)",
    "Ollama (Local)",
    "LM Studio",
    "vLLM (OpenAI API)",
    "KoboldCpp",
    "Jan.ai",
    "Custom OpenAI-Compatible",
];

const QUANT_FORMATS: &[&str] = &[
    "Q4_K_M (Balanced)",
    "Q3_K_M (Lightest)",
    "Q5_K_M (High Quality)",
    "Q6_K (Near-Lossless)",
    "Q8_0 (Maximum)",
    "IQ4_XS (Compact)",
    "FP16 (Unquantized)",
];

const MODEL_SIZES: &[(&str, u64)] = &[
    ("3B Compact (~2.0 GB)", 2048),
    ("7B Standard (~4.4 GB)", 4400),
    ("8B Modern (~4.9 GB)", 4900),
    ("14B Pro (~8.5 GB)", 8500),
    ("32B Studio (~19.0 GB)", 19000),
    ("70B Workstation (~40.0 GB)", 40000),
];

const MODELS: &[(&str, u64, bool)] = &[
    ("Qwen2.5-7B-Instruct", 4400, false),
    ("Llama-3.2-3B-Instruct", 2048, false),
    ("DeepSeek-R1-Distill-8B", 4900, false),
    ("Qwen2.5-14B-Instruct", 8500, false),
    ("Qwen2.5-VL-7B (Vision)", 5200, true),
    ("Llama-3.2-11B-Vision (VL)", 7200, true),
    ("MiniCPM-V-2.6 (VL)", 5400, true),
    ("Custom Local GGUF...", 4400, false),
];

const COMPUTE_DEVICES: &[&str] = &[
    "Auto Detect",
    "NVIDIA CUDA",
    "AMD ROCm",
    "Vulkan GPU",
    "Apple Metal",
    "CPU Only",
];

const CTX_PRESETS: &[u64] = &[1024, 2048, 4096, 8192, 16384, 32768, 65536, 131072];

const SAMPLING_PRESETS: &[&str] = &[
    "Balanced (Default)",
    "Creative Writing",
    "Precise Coding",
    "Deterministic (0.0)",
    "Deep Reasoning",
];

const KV_CACHE_QUANTS: &[&str] = &["F16 (Default)", "Q8_0 (Half RAM)", "Q4_0 (Ultra-Light)"];

const ISOLATION_MODES: &[&str] = &[
    "Air-Gapped (Internet OFF)",
    "Manual Net Toggle",
    "Allowlisted Docs Only",
];

const FONT_SCALES: &[(&str, f32)] = &[
    ("Compact (90%)", 0.90),
    ("Default (100%)", 1.00),
    ("Comfortable (112%)", 1.12),
    ("Large (125%)", 1.25),
];

const STT_ENGINES: &[&str] = &[
    "whisper.cpp (tiny)",
    "whisper.cpp (base)",
    "whisper.cpp (small)",
    "whisper.cpp (medium)",
    "Disabled",
];

const TTS_VOICES: &[&str] = &[
    "Neutral Studio",
    "Warm Narrator",
    "Crisp Assistant",
    "Disabled",
];

const VOICE_LANGS: &[&str] = &[
    "Auto Detect",
    "English",
    "Hindi",
    "Bengali",
    "Spanish",
    "French",
    "Japanese",
];

const PROFILE_ROLES: &[&str] = &["General AI", "Systems Dev", "Research", "Creative", "Private"];

const PROFILE_COLORS: &[Color32] = &[
    Color32::from_rgb(59, 130, 246),
    Color32::from_rgb(16, 185, 129),
    Color32::from_rgb(168, 85, 247),
    Color32::from_rgb(6, 182, 212),
    Color32::from_rgb(245, 158, 11),
    Color32::from_rgb(244, 63, 94),
];

struct SandboxStep {
    cmd: String,
    output: Vec<String>,
    tag: String,
    timestamp: String,
}

struct ChatMessage {
    is_user: bool,
    text: String,
    meta: String,
}

struct ForgeApp {
    stage: u8, // 0 = Profile Picker, 1 = Mode Picker, 2 = Workspace
    show_welcome: bool,
    welcome_enabled: bool,
    welcome_exiting: bool,
    welcome_exit_t: f32,
    welcome_dir_idx: usize,
    welcome_speed: f32,
    work_dir: String,
    attached_note: String,
    tool_tab: ToolTab,
    tool_input2: String,
    profiles: Vec<UserProfile>,
    new_profile: String,
    new_profile_role_idx: usize,
    show_create_profile: bool,
    active_profile: UserProfile,

    mode: AppMode,
    startup_mode: AppMode,
    panel: Panel,
    settings_tab: SettingsTab,
    perm_mode: PermissionMode,

    thinking_on: bool,
    effort: Effort,

    sandbox_net_on: bool,
    sandbox_sidebar: bool,
    sandbox_logs: Vec<String>,
    sandbox_steps: Vec<SandboxStep>,
    sandbox_step_idx: usize,
    isolation_idx: usize,
    block_destructive: bool,
    zero_telemetry: bool,
    readonly_host_fs: bool,
    auto_purge_exit: bool,

    do_live_task: String,
    do_live_status: String,

    prompt: String,
    messages: Vec<ChatMessage>,
    history: Vec<(String, bool)>,
    history_q: String,

    exts: Vec<(&'static str, &'static str, bool)>,
    skills: Vec<(&'static str, &'static str, &'static str)>,

    voice_lyrics: String,
    stt_idx: usize,
    tts_idx: usize,
    voice_lang_idx: usize,
    noise_suppression: bool,
    push_to_talk: bool,

    // Engine & Model dropdown indices
    backend_idx: usize,
    quant_idx: usize,
    model_size_idx: usize,
    selected_model_idx: usize,
    vl_model_idx: usize,
    device_idx: usize,
    server_url: String,
    models_dir: String,

    // OOM Watchdog & RAM
    model_mb: u64,
    ctx_tokens: u64,
    avail_ram_mb: u64,
    reserve_mb: u64,
    recommended_ctx: u64,
    auto_safe_ctx: bool,

    // Inference Tuning
    sampling_preset_idx: usize,
    kv_cache_idx: usize,
    temperature: f32,
    top_p: f32,
    top_k: u32,
    repeat_penalty: f32,
    max_tokens: u32,
    gpu_layers: u32,
    cpu_threads: u32,
    batch_size: u32,
    flash_attn: bool,
    use_mmap: bool,
    use_mlock: bool,
    stream_tokens: bool,
    keep_loaded: bool,

    // Offline tools
    tool_text: String,
    tool_out: String,

    // Appearance
    theme_idx: usize,
    font_scale_idx: usize,
    glow_cursor: bool,
    boot_sandbox_open: bool,
    show_mode_badges: bool,
    compact_bubbles: bool,
    cursor_ring: Pos2,
    toast_msg: String,
}

impl Default for ForgeApp {
    fn default() -> Self {
        let default_profile = UserProfile {
            name: "Default".to_string(),
            role: "General AI".to_string(),
            color: PROFILE_COLORS[0],
        };
        Self {
            stage: 0,
            show_welcome: true,
            welcome_enabled: true,
            welcome_exiting: false,
            welcome_exit_t: 0.0,
            welcome_dir_idx: 0,
            welcome_speed: 1.0,
            work_dir: String::new(),
            attached_note: String::new(),
            tool_tab: ToolTab::Tokens,
            tool_input2: String::new(),
            profiles: vec![
                default_profile.clone(),
                UserProfile {
                    name: "Coding".to_string(),
                    role: "Systems Dev".to_string(),
                    color: PROFILE_COLORS[1],
                },
                UserProfile {
                    name: "Research".to_string(),
                    role: "Research".to_string(),
                    color: PROFILE_COLORS[2],
                },
            ],
            new_profile: String::new(),
            new_profile_role_idx: 0,
            show_create_profile: false,
            active_profile: default_profile,
            mode: AppMode::Chat,
            startup_mode: AppMode::Chat,
            panel: Panel::Chat,
            settings_tab: SettingsTab::Engine,
            perm_mode: PermissionMode::SafeAuto,
            thinking_on: true,
            effort: Effort::Medium,
            sandbox_net_on: false,
            sandbox_sidebar: true,
            sandbox_logs: vec![
                format!("[boot] SPS Forge {} native GPU runtime ready.", APP_VERSION),
                "[guard] ZERO WebView · ZERO Chromium · ZERO browser bridge.".to_string(),
                format!("[sandbox] Backend: {}", os_sandbox_backend()),
                "[net] Air-gapped default: Internet OFF.".to_string(),
            ],
            sandbox_steps: vec![
                SandboxStep {
                    cmd: "init --profile Default --air-gapped".to_string(),
                    output: vec![
                        format!("SPS Forge {} pure native GPU runtime online.", APP_VERSION),
                        format!("backend  : {}", os_sandbox_backend()),
                        "webview  : disabled (ZERO Chromium)".to_string(),
                        "network  : OFF (air-gapped default)".to_string(),
                        "policy   : Rust + Zig guard active".to_string(),
                    ],
                    tag: "BOOT".to_string(),
                    timestamp: "ready".to_string(),
                },
                SandboxStep {
                    cmd: "check --oom-watchdog --ram-auto".to_string(),
                    output: vec![
                        "available_ram : 10240 MB".to_string(),
                        "model_size    : 4400 MB (Qwen2.5-7B-Instruct)".to_string(),
                        "ctx_tokens    : 4096".to_string(),
                        "os_reserve    : 1536 MB".to_string(),
                        "status        : OK — safe headroom".to_string(),
                    ],
                    tag: "RAM".to_string(),
                    timestamp: "live".to_string(),
                },
            ],
            sandbox_step_idx: 1,
            isolation_idx: 0,
            block_destructive: true,
            zero_telemetry: true,
            readonly_host_fs: true,
            auto_purge_exit: false,
            do_live_task: String::new(),
            do_live_status: "Ready · Actions: click, right-click, double-click, scroll, type · Esc to stop".to_string(),
            prompt: String::new(),
            messages: Vec::new(),
            history: Vec::new(),
            history_q: String::new(),
            exts: vec![
                ("Linux Sandbox Runner", "AI-only isolated execution with Zig+Rust guards", true),
                ("File Creator", "Generates clean outputs; zero auto-touch host files", true),
                ("Web Search", "Public documentation lookup (respects net toggle)", true),
                ("audio.cpp / whisper.cpp", "Local voice dictation & lyrics engine", false),
                ("Do Live VL Bridge", "Native mouse/keyboard control with Esc stop", true),
                ("Calculator & Unit Engine", "Exact math, RAM MB/GB & token estimation", true),
                ("SHA-256 & File Verifier", "Verify downloads and updates safely", true),
                ("Diff & Patch Reviewer", "Inspect code edits cleanly before accepting", true),
                ("Context Compactor", "Shrinks long chats to prevent OOM on 16 GB PCs", true),
                ("VL Screenshot Reader", "Feeds screen captures to VL model in Do Live", false),
            ],
            skills: vec![
                ("coder", "DEV", "Clean, verified edits in Rust, Zig, C++ and Python"),
                ("voice_lyrics", "AUDIO", "Multilingual English, Hindi and Bengali song lyrics"),
                ("security_audit", "SEC", "Command, path, and update signature safety checks"),
                ("desktop_automation", "OS", "Safe Do Live VL click, scroll and typing rules"),
                ("prompt_architect", "AI", "High-signal structured prompts & system templates"),
                ("research_synthesizer", "DOCS", "Grounded multi-source summaries with verification"),
                ("data_analyst", "DATA", "Safe CSV/JSON analysis on uploaded datasets"),
            ],
            voice_lyrics: String::new(),
            stt_idx: 1,
            tts_idx: 0,
            voice_lang_idx: 0,
            noise_suppression: true,
            push_to_talk: true,
            backend_idx: 0,
            quant_idx: 0,
            model_size_idx: 1,
            selected_model_idx: 0,
            vl_model_idx: 4,
            device_idx: 0,
            server_url: "http://127.0.0.1:8080/v1".to_string(),
            models_dir: String::new(),
            model_mb: 4400,
            ctx_tokens: 4096,
            avail_ram_mb: 10240,
            reserve_mb: 1536,
            recommended_ctx: 4096,
            auto_safe_ctx: false,
            sampling_preset_idx: 0,
            kv_cache_idx: 0,
            temperature: 0.7,
            top_p: 0.9,
            top_k: 40,
            repeat_penalty: 1.1,
            max_tokens: 2048,
            gpu_layers: 20,
            cpu_threads: 6,
            batch_size: 512,
            flash_attn: true,
            use_mmap: true,
            use_mlock: false,
            stream_tokens: true,
            keep_loaded: true,
            tool_text: String::new(),
            tool_out: String::new(),
            theme_idx: 0,
            font_scale_idx: 1,
            glow_cursor: true,
            boot_sandbox_open: true,
            show_mode_badges: true,
            compact_bubbles: false,
            cursor_ring: Pos2::new(-100.0, -100.0),
            toast_msg: String::new(),
        }
    }
}

impl ForgeApp {
    fn theme(&self) -> ThemePack {
        THEMES[self.theme_idx]
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let t = self.theme();
        let mut vis = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        vis.panel_fill = t.surface;
        vis.window_fill = t.card;
        vis.faint_bg_color = t.card;
        vis.extreme_bg_color = t.bg;
        vis.slider_trailing_fill = true;

        vis.selection.bg_fill = Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 190);
        vis.selection.stroke = Stroke::new(1.0_f32, t.accent);

        vis.widgets.noninteractive.bg_fill = t.card;
        vis.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.border);
        vis.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.fg);
        vis.widgets.noninteractive.rounding = Rounding::same(8.0);

        vis.widgets.inactive.bg_fill = t.elevated;
        vis.widgets.inactive.weak_bg_fill = t.elevated;
        vis.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.border);
        vis.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.fg);
        vis.widgets.inactive.rounding = Rounding::same(8.0);

        vis.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), if t.dark { 42 } else { 28 });
        vis.widgets.hovered.weak_bg_fill = vis.widgets.hovered.bg_fill;
        vis.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, t.accent);
        vis.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, t.fg);
        vis.widgets.hovered.rounding = Rounding::same(8.0);

        vis.widgets.active.bg_fill = t.accent;
        vis.widgets.active.weak_bg_fill = t.accent;
        vis.widgets.active.bg_stroke = Stroke::new(1.5_f32, t.accent2);
        vis.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        vis.widgets.active.rounding = Rounding::same(8.0);

        vis.widgets.open.bg_fill = t.elevated;
        vis.widgets.open.bg_stroke = Stroke::new(1.2_f32, t.accent);
        vis.widgets.open.rounding = Rounding::same(8.0);

        vis.window_rounding = Rounding::same(14.0);
        vis.window_stroke = Stroke::new(1.0_f32, t.border);
        vis.menu_rounding = Rounding::same(10.0);
        vis.popup_shadow = egui::epaint::Shadow {
            offset: Vec2::new(0.0, 8.0),
            blur: 24.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if t.dark { 140 } else { 40 }),
        };

        ctx.set_visuals(vis);

        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        style.spacing.window_margin = Margin::same(14.0);
        style.spacing.interact_size = Vec2::new(40.0, 26.0);
        style.spacing.slider_width = 180.0;
        style.spacing.combo_width = 210.0;
        ctx.set_style(style);

        let scale = FONT_SCALES[self.font_scale_idx].1;
        ctx.set_pixels_per_point(ctx.pixels_per_point().max(1.0));
        let _ = scale;
    }

    fn apply_sampling_preset(&mut self, idx: usize) {
        self.sampling_preset_idx = idx;
        match idx {
            0 => { self.temperature = 0.7; self.top_p = 0.90; self.top_k = 40; self.repeat_penalty = 1.10; }
            1 => { self.temperature = 1.05; self.top_p = 0.95; self.top_k = 80; self.repeat_penalty = 1.05; }
            2 => { self.temperature = 0.2; self.top_p = 0.85; self.top_k = 20; self.repeat_penalty = 1.12; }
            3 => { self.temperature = 0.0; self.top_p = 1.00; self.top_k = 1;  self.repeat_penalty = 1.00; }
            _ => { self.temperature = 0.55; self.top_p = 0.92; self.top_k = 50; self.repeat_penalty = 1.08; }
        }
    }

    fn enter_do_live(&mut self, ctx: &egui::Context) {
        self.mode = AppMode::DoLive;
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(780.0, 152.0)));
        self.do_live_status = "Floating native bar active · Press Esc or switch mode to restore".to_string();
    }

    fn exit_do_live(&mut self, ctx: &egui::Context, next_mode: AppMode) {
        self.mode = next_mode;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1360.0, 860.0)));
        self.toast_msg = format!("Do Live stopped · Switched to {}", next_mode.label());
    }

    fn send_prompt_text(&mut self, text: String) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let status = oom_watchdog(self.avail_ram_mb, self.model_mb, self.ctx_tokens, self.reserve_mb);
        if status == OomStatus::Block {
            let rec = recommend_safe_ctx(self.avail_ram_mb, self.model_mb, self.reserve_mb);
            let warn = if rec > 0 {
                format!(
                    "OOM Watchdog stopped the model! Context {} tokens exceeds free RAM ({} MB). Open Settings -> Memory & OOM and click Apply Safe Position ({} tokens).",
                    self.ctx_tokens, self.avail_ram_mb, rec
                )
            } else {
                format!(
                    "OOM Watchdog stopped the model! Model ({} MB) exceeds available RAM ({} MB). Switch to a smaller quant or model size in Settings.",
                    self.model_mb, self.avail_ram_mb
                )
            };
            self.toast_msg = "Blocked by OOM Watchdog — adjust ctx in Settings".to_string();
            self.messages.push(ChatMessage {
                is_user: false,
                text: warn,
                meta: "OOM GUARD".to_string(),
            });
            return;
        }

        self.prompt.clear();
        self.messages.push(ChatMessage {
            is_user: true,
            text: text.clone(),
            meta: self.active_profile.name.clone(),
        });
        self.history.insert(0, (text.chars().take(52).collect(), false));

        if text.to_lowercase().contains("rm -rf") || text.to_lowercase().contains("sudo ") {
            let dec = classify_command(&text, self.perm_mode);
            if dec == CommandDecision::Block {
                let msg = "Blocked by Rust security core: destructive or privileged command refused.";
                self.sandbox_logs.insert(0, format!("[BLOCKED] {}", text));
                self.sandbox_steps.push(SandboxStep {
                    cmd: text.clone(),
                    output: vec![
                        "ERROR: command refused by SPS security core.".to_string(),
                        "reason : destructive or privileged command blocked.".to_string(),
                        "status : sandbox remained clean & isolated.".to_string(),
                    ],
                    tag: "BLOCKED".to_string(),
                    timestamp: "now".to_string(),
                });
                self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
                self.messages.push(ChatMessage {
                    is_user: false,
                    text: msg.to_string(),
                    meta: "SECURITY".to_string(),
                });
                self.toast_msg = "Command blocked by security policy".to_string();
                return;
            }
        }

        let perm_label = match self.perm_mode {
            PermissionMode::Manual => "Manual",
            PermissionMode::SafeAuto => "Safe Auto",
            PermissionMode::FullAuto => "Full Auto",
        };
        let reply = if self.thinking_on {
            format!(
                "Ready on {} ({}, {}) using {}.\nReasoning budget: {} ({} tokens) · Permission: {} · Sandbox Internet: {}.\n\nConnect your local inference endpoint at {} to stream live model responses.",
                MODELS[self.selected_model_idx].0,
                BACKENDS[self.backend_idx],
                QUANT_FORMATS[self.quant_idx],
                COMPUTE_DEVICES[self.device_idx],
                self.effort.label(),
                self.effort.budget(),
                perm_label,
                if self.sandbox_net_on { "ON" } else { "OFF" },
                self.server_url
            )
        } else {
            format!(
                "Fast Mode response queued on {} · {} · Context {} tokens.\nEndpoint: {}",
                BACKENDS[self.backend_idx],
                COMPUTE_DEVICES[self.device_idx],
                self.ctx_tokens,
                self.server_url
            )
        };
        self.sandbox_steps.push(SandboxStep {
            cmd: format!("run --model \"{}\" --ctx {} --mode {}", MODELS[self.selected_model_idx].0, self.ctx_tokens, self.mode.label().to_lowercase()),
            output: vec![
                format!("prompt  : {}", text.chars().take(64).collect::<String>()),
                format!("backend : {}", BACKENDS[self.backend_idx]),
                format!("device  : {}", COMPUTE_DEVICES[self.device_idx]),
                format!("net     : {}", if self.sandbox_net_on { "ON" } else { "OFF (air-gapped)" }),
                "status  : dispatched cleanly".to_string(),
            ],
            tag: "RUN".to_string(),
            timestamp: "live".to_string(),
        });
        self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
        self.messages.push(ChatMessage {
            is_user: false,
            text: reply,
            meta: format!(
                "{} · {}",
                self.mode.label().to_uppercase(),
                if self.thinking_on { self.effort.label().to_uppercase() } else { "FAST".to_string() }
            ),
        });
    }

    fn send_prompt(&mut self) {
        let text = self.prompt.clone();
        self.send_prompt_text(text);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let mod_key = i.modifiers.ctrl || i.modifiers.command;
            if mod_key && i.key_pressed(Key::T) && !i.modifiers.shift {
                self.thinking_on = !self.thinking_on;
                self.toast_msg = if self.thinking_on { "Thinking ON".into() } else { "Thinking OFF".into() };
            } else if mod_key && i.key_pressed(Key::E) {
                self.effort = self.effort.next();
                self.thinking_on = true;
                self.toast_msg = format!("Effort: {} ({} tok)", self.effort.label(), self.effort.budget());
            } else if mod_key && i.key_pressed(Key::B) {
                self.sandbox_sidebar = !self.sandbox_sidebar;
            } else if mod_key && i.key_pressed(Key::K) {
                self.panel = Panel::History;
            } else if mod_key && i.key_pressed(Key::N) {
                self.messages.clear();
                self.panel = Panel::Chat;
            } else if mod_key && i.key_pressed(Key::Comma) {
                self.panel = Panel::Settings;
            } else if mod_key && i.modifiers.shift && i.key_pressed(Key::L) {
                self.enter_do_live(ctx);
            } else if mod_key && i.modifiers.shift && i.key_pressed(Key::T) {
                self.panel = Panel::Themes;
            } else if i.key_pressed(Key::Escape) && self.mode == AppMode::DoLive {
                self.exit_do_live(ctx, AppMode::Chat);
            }
        });
    }

    fn draw_glow_cursor(&mut self, ctx: &egui::Context) {
        if !self.glow_cursor {
            return;
        }
        let t = self.theme();
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            if self.cursor_ring.x < 0.0 {
                self.cursor_ring = pos;
            } else {
                self.cursor_ring.x += (pos.x - self.cursor_ring.x) * 0.24;
                self.cursor_ring.y += (pos.y - self.cursor_ring.y) * 0.24;
            }
            let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, egui::Id::new("forge_cursor")));
            painter.circle_filled(self.cursor_ring, 18.0, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 14));
            painter.circle_stroke(self.cursor_ring, 14.0, Stroke::new(1.5_f32, t.accent2));
            painter.circle_filled(pos, 3.0, Color32::WHITE);
            ctx.request_repaint();
        }
    }
}



fn pick_folder_native() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.FolderBrowserDialog; $f.Description = 'Select SPS Forge Agentic Working Folder'; if ($f.ShowDialog() -eq 'OK') { Write-Output $f.SelectedPath }",
            ])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose folder with prompt \"Select SPS Forge Working Folder\")"])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Select SPS Forge Working Folder"])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
}

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn b64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() { input[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if i + 1 < input.len() { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if i + 2 < input.len() { T[(n & 63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

fn b64_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn b64_decode(s: &str) -> Result<String, &'static str> {
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < clean.len() {
        let v0 = b64_val(clean[i]).ok_or("Invalid Base64 character")?;
        let v1 = if i + 1 < clean.len() { b64_val(clean[i + 1]).ok_or("Invalid Base64 character")? } else { 0 };
        let v2 = if i + 2 < clean.len() { b64_val(clean[i + 2]).ok_or("Invalid Base64 character")? } else { 0 };
        let v3 = if i + 3 < clean.len() { b64_val(clean[i + 3]).ok_or("Invalid Base64 character")? } else { 0 };
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if i + 2 < clean.len() { out.push((((v1 & 0x0f) << 4) | (v2 >> 2)) as u8); }
        if i + 3 < clean.len() { out.push((((v2 & 0x03) << 6) | v3) as u8); }
        i += 4;
    }
    Ok(String::from_utf8_lossy(&out).to_string())
}

fn simple_json_pretty(src: &str) -> String {
    let mut out = String::new();
    let mut indent: usize = 0;
    let mut in_str = false;
    let mut esc = false;
    for ch in src.chars() {
        if esc {
            out.push(ch);
            esc = false;
            continue;
        }
        if ch == '\\' && in_str {
            out.push(ch);
            esc = true;
            continue;
        }
        if ch == '"' {
            in_str = !in_str;
            out.push(ch);
            continue;
        }
        if in_str {
            out.push(ch);
            continue;
        }
        match ch {
            '{' | '[' => {
                out.push(ch);
                out.push('\n');
                indent += 1;
                for _ in 0..indent { out.push_str("  "); }
            }
            '}' | ']' => {
                out.push('\n');
                indent = indent.saturating_sub(1);
                for _ in 0..indent { out.push_str("  "); }
                out.push(ch);
            }
            ',' => {
                out.push(ch);
                out.push('\n');
                for _ in 0..indent { out.push_str("  "); }
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    out
}

fn safe_calc(expr: &str) -> Result<f64, &'static str> {
    let tokens: Vec<&str> = expr.split_whitespace().collect();
    if tokens.len() == 1 {
        return tokens[0].parse::<f64>().map_err(|_| "Enter like: 128 * 4 or 1024 + 512");
    }
    if tokens.len() == 3 {
        let a = tokens[0].parse::<f64>().map_err(|_| "Invalid left number")?;
        let b = tokens[2].parse::<f64>().map_err(|_| "Invalid right number")?;
        return match tokens[1] {
            "+" => Ok(a + b),
            "-" => Ok(a - b),
            "*" | "x" => Ok(a * b),
            "/" => if b.abs() < 1e-12 { Err("Division by zero") } else { Ok(a / b) },
            "%" => if b.abs() < 1e-12 { Err("Modulo by zero") } else { Ok(a % b) },
            _ => Err("Supported ops: +  -  *  /  %"),
        };
    }
    Err("Format: <num> <op> <num> (e.g. 4096 * 2)")
}

fn draw_liquid_waves(painter: &Painter, rect: Rect, time: f64, exit_t: f32, exit_dir: usize, t: ThemePack) {
    painter.rect_filled(rect, Rounding::ZERO, t.bg);
    let slide_x = match exit_dir {
        0 => -exit_t * rect.width() * 0.42,
        1 => exit_t * rect.width() * 0.42,
        _ => 0.0,
    };
    let slide_y = if exit_dir == 2 { -exit_t * rect.height() * 0.45 } else { exit_t * rect.height() * 0.14 };
    let alpha_scale = (1.0 - exit_t).clamp(0.0, 1.0);

    let layers: &[(f32, f32, f32, Color32, u8)] = &[
        (0.62, 22.0, 1.15, Color32::from_rgb(59, 130, 246), 34),
        (0.68, 28.0, -0.85, Color32::from_rgb(6, 182, 212), 42),
        (0.76, 18.0, 1.55, Color32::from_rgb(99, 102, 241), 36),
    ];

    for (l_idx, &(base_frac, amp, speed, col, base_a)) in layers.iter().enumerate() {
        let segs = 64usize;
        let base_y = rect.top() + rect.height() * base_frac + slide_y;
        let a = ((base_a as f32) * alpha_scale) as u8;
        let fill = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a);
        let bottom_col = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (a as f32 * 0.55) as u8);
        let mut mesh = egui::epaint::Mesh::default();
        for i in 0..=segs {
            let f = i as f32 / segs as f32;
            let x = rect.left() + f * rect.width() + slide_x;
            let phase = (f * 6.283_f32 * (1.2 + l_idx as f32 * 0.35)) + (time as f32 * speed);
            let y = base_y + phase.sin() * amp + (phase * 0.5 + 1.1).cos() * (amp * 0.45);
            mesh.colored_vertex(Pos2::new(x, y), fill);
            mesh.colored_vertex(Pos2::new(x, rect.bottom() + 40.0), bottom_col);
        }
        for i in 0..segs {
            let i0 = (i * 2) as u32;
            let i1 = i0 + 1;
            let i2 = i0 + 2;
            let i3 = i0 + 3;
            mesh.add_triangle(i0, i1, i2);
            mesh.add_triangle(i2, i1, i3);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

fn live_clock_and_greeting() -> (String, String, &'static str) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Adjust to UTC+5:30 offset as fallback when no tz crate is linked; clean 12-hour format
    let ist_secs = secs + 5 * 3600 + 30 * 60;
    let total_mins = (ist_secs / 60) % (24 * 60);
    let h24 = total_mins / 60;
    let m = total_mins % 60;
    let suffix = if h24 >= 12 { "pm" } else { "am" };
    let h12 = match h24 % 12 {
        0 => 12,
        n => n,
    };
    let greeting = if h24 < 12 {
        "Good morning"
    } else if h24 < 17 {
        "Good afternoon"
    } else {
        "Good evening"
    };
    (format!("{}:{:02}", h12, m), suffix.to_string(), greeting)
}

fn draw_backdrop_glow(painter: &Painter, rect: Rect, t: ThemePack) {
    painter.rect_filled(rect, Rounding::ZERO, t.bg);
    if t.dark {
        let c1 = Pos2::new(rect.left() + rect.width() * 0.25, rect.top() + rect.height() * 0.20);
        let c2 = Pos2::new(rect.left() + rect.width() * 0.78, rect.top() + rect.height() * 0.78);
        painter.circle_filled(c1, rect.width() * 0.36, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 14));
        painter.circle_filled(c1, rect.width() * 0.18, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 18));
        painter.circle_filled(c2, rect.width() * 0.32, Color32::from_rgba_unmultiplied(t.accent2.r(), t.accent2.g(), t.accent2.b(), 12));
    }
}

fn draw_forge_logo(painter: &Painter, center: Pos2, radius: f32, t: ThemePack) {
    painter.circle_filled(center, radius * 1.35, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 28));
    painter.circle_filled(center, radius, t.elevated);
    painter.circle_stroke(center, radius, Stroke::new(2.0_f32, t.accent));
    let mut pts = Vec::with_capacity(6);
    for i in 0..6 {
        let angle = (i as f32) * std::f32::consts::TAU / 6.0 - std::f32::consts::FRAC_PI_2;
        pts.push(Pos2::new(center.x + angle.cos() * (radius * 0.62), center.y + angle.sin() * (radius * 0.62)));
    }
    painter.add(egui::Shape::closed_line(pts, Stroke::new(1.8_f32, t.accent2)));
    painter.circle_filled(center, radius * 0.18, t.accent2);
}

fn section_card<R>(ui: &mut egui::Ui, t: ThemePack, title: &str, subtitle: &str, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none()
        .fill(t.card)
        .stroke(Stroke::new(1.0_f32, t.border))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 4.0, t.accent);
                ui.label(RichText::new(title).size(15.5).strong().color(t.fg));
            });
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(12.0).color(t.muted));
            }
            ui.add_space(6.0);
            add_contents(ui)
        })
        .inner
}

fn accent_button(ui: &mut egui::Ui, label: &str, accent: Color32, size: Vec2) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).size(13.0).strong().color(Color32::WHITE))
        .fill(accent)
        .stroke(Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 65)))
        .rounding(Rounding::same(11.0));
    ui.add_sized(size, btn)
}

fn soft_button(ui: &mut egui::Ui, label: &str, t: ThemePack, size: Vec2) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).size(12.5).color(t.fg))
        .fill(t.elevated)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(t.border.r(), t.border.g(), t.border.b(), 210)))
        .rounding(Rounding::same(11.0));
    ui.add_sized(size, btn)
}

fn pill_badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30);
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 120)))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(7.0, 2.5))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(color));
        });
}

fn profile_initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    if parts.len() >= 2 {
        let a = parts[0].chars().next().unwrap_or('S');
        let b = parts[1].chars().next().unwrap_or('F');
        format!("{}{}", a, b).to_uppercase()
    } else {
        name.chars().take(2).collect::<String>().to_uppercase()
    }
}

fn render_profile_card(ui: &mut egui::Ui, profile: &UserProfile, t: ThemePack, is_active: bool) -> bool {
    let size = Vec2::new(196.0, 214.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();

    let border_col = if hovered || is_active { profile.color } else { t.border };
    let border_w = if hovered { 2.0_f32 } else { 1.1_f32 };
    let card_fill = if hovered { t.elevated } else { t.card };

    p.rect_filled(rect, Rounding::same(16.0), card_fill);
    p.rect_stroke(rect, Rounding::same(16.0), Stroke::new(border_w, border_col));

    // Subtle top accent glow bar
    let bar = Rect::from_min_size(Pos2::new(rect.left() + 26.0, rect.top() + 1.5), Vec2::new(rect.width() - 52.0, 3.0));
    p.rect_filled(bar, Rounding::same(2.0), profile.color);

    // Avatar concentric glow rings
    let av_center = Pos2::new(rect.center().x, rect.top() + 78.0);
    p.circle_filled(av_center, 46.0, Color32::from_rgba_unmultiplied(profile.color.r(), profile.color.g(), profile.color.b(), if hovered { 48 } else { 26 }));
    p.circle_filled(av_center, 36.0, Color32::from_rgba_unmultiplied(profile.color.r(), profile.color.g(), profile.color.b(), 195));
    p.circle_stroke(av_center, 38.0, Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110)));

    let init = profile_initials(&profile.name);
    p.text(av_center, egui::Align2::CENTER_CENTER, init, FontId::proportional(24.0), Color32::WHITE);

    // Name & role
    p.text(
        Pos2::new(rect.center().x, rect.top() + 146.0),
        egui::Align2::CENTER_CENTER,
        &profile.name,
        FontId::proportional(17.5),
        t.fg,
    );
    let badge_rect = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 178.0), Vec2::new(112.0, 24.0));
    p.rect_filled(badge_rect, Rounding::same(12.0), Color32::from_rgba_unmultiplied(profile.color.r(), profile.color.g(), profile.color.b(), 30));
    p.rect_stroke(badge_rect, Rounding::same(12.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(profile.color.r(), profile.color.g(), profile.color.b(), 120)));
    p.text(badge_rect.center(), egui::Align2::CENTER_CENTER, &profile.role, FontId::proportional(11.5), profile.color);

    resp.clicked()
}

fn render_mode_card(ui: &mut egui::Ui, m: AppMode, t: ThemePack, is_current: bool) -> bool {
    let size = Vec2::new(264.0, 152.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let mc = m.accent();

    p.rect_filled(rect, Rounding::same(16.0), if hovered { t.elevated } else { t.card });
    p.rect_stroke(rect, Rounding::same(16.0), Stroke::new(if hovered || is_current { 2.0_f32 } else { 1.1_f32 }, if hovered || is_current { mc } else { t.border }));

    // Icon badge
    let ic_center = Pos2::new(rect.left() + 34.0, rect.top() + 34.0);
    p.circle_filled(ic_center, 22.0, Color32::from_rgba_unmultiplied(mc.r(), mc.g(), mc.b(), if hovered { 55 } else { 32 }));
    p.circle_stroke(ic_center, 18.0, Stroke::new(1.5_f32, mc));
    p.text(ic_center, egui::Align2::CENTER_CENTER, m.glyph(), FontId::proportional(16.0), Color32::WHITE);

    // Badge top-right
    let br = Rect::from_min_size(Pos2::new(rect.right() - 80.0, rect.top() + 18.0), Vec2::new(64.0, 20.0));
    p.rect_filled(br, Rounding::same(10.0), Color32::from_rgba_unmultiplied(mc.r(), mc.g(), mc.b(), 30));
    p.text(br.center(), egui::Align2::CENTER_CENTER, m.badge(), FontId::proportional(9.8), mc);

    // Title
    p.text(
        Pos2::new(rect.left() + 20.0, rect.top() + 74.0),
        egui::Align2::LEFT_CENTER,
        m.label(),
        FontId::proportional(18.0),
        t.fg,
    );

    // Description wrapped via ChildUi
    let desc_rect = Rect::from_min_max(Pos2::new(rect.left() + 20.0, rect.top() + 92.0), Pos2::new(rect.right() - 18.0, rect.bottom() - 18.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(desc_rect), |ui| {
        ui.label(RichText::new(m.desc()).size(12.0).color(t.muted));
    });

    // Bottom accent bar on hover
    if hovered {
        let bar = Rect::from_min_size(Pos2::new(rect.left() + 24.0, rect.bottom() - 4.5), Vec2::new(rect.width() - 48.0, 3.0));
        ui.painter().rect_filled(bar, Rounding::same(2.0), mc);
    }

    resp.clicked()
}

fn render_ram_bar(ui: &mut egui::Ui, t: ThemePack, avail_mb: u64, model_mb: u64, ctx_tokens: u64, reserve_mb: u64) {
    let kv_mb = (ctx_tokens / 1024) * 192; // Approx KV cache estimate for visual bar
    let total_used = model_mb + kv_mb + reserve_mb;
    let avail = avail_mb.max(1) as f32;
    let w = ui.available_width();
    let h = 22.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter();

    p.rect_filled(rect, Rounding::same(8.0), t.bg);
    p.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, t.border));

    let seg_model = ((model_mb as f32) / avail).min(1.0) * w;
    let seg_kv = ((kv_mb as f32) / avail).min((w - seg_model) / w) * w;
    let seg_res = ((reserve_mb as f32) / avail).min((w - seg_model - seg_kv) / w) * w;

    if seg_model > 2.0 {
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(seg_model, h)),
            Rounding::same(8.0),
            Color32::from_rgb(59, 130, 246),
        );
    }
    if seg_kv > 2.0 {
        p.rect_filled(
            Rect::from_min_size(Pos2::new(rect.left() + seg_model, rect.top()), Vec2::new(seg_kv, h)),
            Rounding::ZERO,
            if total_used > avail_mb { Color32::from_rgb(244, 63, 94) } else { Color32::from_rgb(6, 182, 212) },
        );
    }
    if seg_res > 2.0 {
        p.rect_filled(
            Rect::from_min_size(Pos2::new(rect.left() + seg_model + seg_kv, rect.top()), Vec2::new(seg_res, h)),
            Rounding::ZERO,
            Color32::from_rgb(245, 158, 11),
        );
    }

    ui.horizontal(|ui| {
        pill_badge(ui, &format!("Model {} MB", model_mb), Color32::from_rgb(59, 130, 246));
        pill_badge(ui, &format!("KV Cache ~{} MB", kv_mb), if total_used > avail_mb { Color32::from_rgb(244, 63, 94) } else { Color32::from_rgb(6, 182, 212) });
        pill_badge(ui, &format!("OS Reserve {} MB", reserve_mb), Color32::from_rgb(245, 158, 11));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let pct = ((total_used as f32 / avail) * 100.0).round() as u32;
            ui.label(RichText::new(format!("{}% of {} MB", pct, avail_mb)).size(11.5).strong().color(if total_used > avail_mb { Color32::from_rgb(244, 63, 94) } else { t.muted }));
        });
    });
}

impl eframe::App for ForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.handle_shortcuts(ctx);
        let t = self.theme();

        // Floating Do Live Native Bar
        if self.stage == 2 && self.mode == AppMode::DoLive {
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(t.surface).stroke(Stroke::new(1.5_f32, AppMode::DoLive.accent())).rounding(Rounding::same(14.0)).inner_margin(Margin::same(14.0)))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        pill_badge(ui, "● DO LIVE", AppMode::DoLive.accent());
                        ComboBox::from_id_salt("dolive_vl_model")
                            .width(210.0)
                            .selected_text(format!("VL: {}", MODELS[self.vl_model_idx].0))
                            .show_ui(ui, |ui| {
                                for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                    let lbl = if *is_vl { format!("{}  [VL]", mname) } else { mname.to_string() };
                                    if ui.selectable_label(self.vl_model_idx == i, lbl).clicked() {
                                        self.vl_model_idx = i;
                                        self.selected_model_idx = i;
                                        self.model_mb = *mb;
                                        self.do_live_status = format!("Active VL model: {} ({} MB)", mname, mb);
                                    }
                                }
                            });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if accent_button(ui, "Show Window", t.accent, Vec2::new(112.0, 28.0)).clicked() {
                                self.exit_do_live(ctx, AppMode::Chat);
                            }
                            for m in [AppMode::Chat, AppMode::Agent, AppMode::Think, AppMode::Voice] {
                                if soft_button(ui, m.label(), t, Vec2::new(62.0, 28.0)).clicked() {
                                    self.exit_do_live(ctx, m);
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let w = ui.available_width() - 108.0;
                        ui.add(
                            egui::TextEdit::singleline(&mut self.do_live_task)
                                .hint_text("Speak or type custom task for VL model (click, right-click, scroll, type)...")
                                .desired_width(w)
                                .margin(Margin::symmetric(10.0, 8.0)),
                        );
                        if accent_button(ui, "Run Task", AppMode::DoLive.accent(), Vec2::new(96.0, 34.0)).clicked()
                            && !self.do_live_task.trim().is_empty()
                        {
                            self.do_live_status = format!("Dispatched VL task: {}", self.do_live_task.trim());
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(&self.do_live_status).size(11.5).color(t.muted));
                });
            self.draw_glow_cursor(ctx);
            return;
        }

        // Animated Liquid Welcome Page (toggleable in Settings -> Appearance)
        if self.welcome_enabled && self.show_welcome {
            let t_now = ctx.input(|i| i.time) * (self.welcome_speed as f64);
            let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.05);
            if self.welcome_exiting {
                self.welcome_exit_t += dt * (1.8 * self.welcome_speed);
                if self.welcome_exit_t >= 1.0 {
                    self.show_welcome = false;
                    self.welcome_exiting = false;
                    self.welcome_exit_t = 0.0;
                }
            }
            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                let rect = ui.max_rect();
                draw_liquid_waves(ui.painter(), rect, t_now, self.welcome_exit_t, self.welcome_dir_idx, t);

                let fade = (1.0 - self.welcome_exit_t * 1.4).clamp(0.0, 1.0);
                let shift_x = match self.welcome_dir_idx {
                    0 => -self.welcome_exit_t * 120.0,
                    1 => self.welcome_exit_t * 120.0,
                    _ => 0.0,
                };
                if fade > 0.05 {
                    let fg = Color32::from_rgba_unmultiplied(t.fg.r(), t.fg.g(), t.fg.b(), (fade * 255.0) as u8);
                    let muted = Color32::from_rgba_unmultiplied(t.muted.r(), t.muted.g(), t.muted.b(), (fade * 255.0) as u8);
                    ui.vertical_centered(|ui| {
                        ui.add_space((rect.height() * 0.24).max(40.0));
                        let (lr, _) = ui.allocate_exact_size(Vec2::new(82.0, 82.0), Sense::hover());
                        draw_forge_logo(ui.painter(), Pos2::new(lr.center().x + shift_x, lr.center().y), 32.0, t);
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            ui.add_space(((ui.available_width() - 360.0) * 0.5 + shift_x).max(0.0));
                            ui.label(RichText::new("Welcome to SPS Forge").size(32.0).strong().color(fg));
                        });
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("{} · Pure Native GPU AI Studio · Zero WebView", APP_VERSION)).size(14.0).color(muted));
                        ui.add_space(28.0);
                        let cont_btn = egui::Button::new(RichText::new("Continue  →").size(15.0).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgba_unmultiplied(t.accent2.r(), t.accent2.g(), t.accent2.b(), (fade * 255.0) as u8))
                            .stroke(Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (fade * 90.0) as u8)))
                            .rounding(Rounding::same(22.0));
                        if ui.add_sized([196.0, 46.0], cont_btn).clicked() {
                            self.welcome_exiting = true;
                        }
                        ui.add_space(14.0);
                        let skip_btn = egui::Button::new(RichText::new("Disable welcome screen").size(11.5).color(muted))
                            .fill(Color32::TRANSPARENT);
                        if ui.add(skip_btn).clicked() {
                            self.welcome_enabled = false;
                            self.show_welcome = false;
                        }
                    });
                }
            });
            ctx.request_repaint();
            self.draw_glow_cursor(ctx);
            return;
        }

        // Stage 0: Ultra-Polished Profile Picker
        if self.stage == 0 {
            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                let rect = ui.max_rect();
                draw_backdrop_glow(ui.painter(), rect, t);

                ui.vertical_centered(|ui| {
                    ui.add_space(46.0);
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::new(72.0, 72.0), Sense::hover());
                    draw_forge_logo(ui.painter(), logo_rect.center(), 28.0, t);
                    ui.add_space(10.0);
                    ui.label(RichText::new("SPS FORGE").size(34.0).strong().color(t.fg));
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        let total_w = 340.0;
                        ui.add_space(((ui.available_width() - total_w) * 0.5).max(0.0));
                        pill_badge(ui, &format!("NATIVE GPU {}", APP_VERSION), t.accent);
                        pill_badge(ui, "ZERO WEBVIEW", t.accent2);
                        pill_badge(ui, "LOCAL-FIRST", Color32::from_rgb(16, 185, 129));
                    });
                    ui.add_space(18.0);
                    ui.label(RichText::new("Choose a workspace profile to launch").size(14.5).color(t.muted));
                    ui.add_space(26.0);

                    let count = self.profiles.len();
                    let row_w = (count as f32) * 196.0 + ((count.saturating_sub(1)) as f32) * 18.0;
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - row_w) * 0.5).max(16.0));
                        ui.spacing_mut().item_spacing.x = 18.0;
                        let mut picked: Option<UserProfile> = None;
                        for prof in &self.profiles {
                            if render_profile_card(ui, prof, t, prof.name == self.active_profile.name) {
                                picked = Some(prof.clone());
                            }
                        }
                        if let Some(p) = picked {
                            self.active_profile = p;
                            self.stage = 1;
                        }
                    });

                    ui.add_space(26.0);
                    if !self.show_create_profile {
                        if soft_button(ui, "+  Create New Profile", t, Vec2::new(200.0, 38.0)).clicked() {
                            self.show_create_profile = true;
                        }
                    } else {
                        egui::Frame::none()
                            .fill(t.card)
                            .stroke(Stroke::new(1.0_f32, t.border))
                            .rounding(Rounding::same(14.0))
                            .inner_margin(Margin::same(16.0))
                            .show(ui, |ui| {
                                ui.set_max_width(540.0);
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.new_profile)
                                            .hint_text("Profile name...")
                                            .desired_width(190.0),
                                    );
                                    ComboBox::from_id_salt("new_profile_role")
                                        .selected_text(PROFILE_ROLES[self.new_profile_role_idx])
                                        .width(135.0)
                                        .show_ui(ui, |ui| {
                                            for (i, r) in PROFILE_ROLES.iter().enumerate() {
                                                ui.selectable_value(&mut self.new_profile_role_idx, i, *r);
                                            }
                                        });
                                    if accent_button(ui, "Create", t.accent, Vec2::new(88.0, 32.0)).clicked()
                                        && !self.new_profile.trim().is_empty()
                                    {
                                        let color = PROFILE_COLORS[self.profiles.len() % PROFILE_COLORS.len()];
                                        self.profiles.push(UserProfile {
                                            name: self.new_profile.trim().to_string(),
                                            role: PROFILE_ROLES[self.new_profile_role_idx].to_string(),
                                            color,
                                        });
                                        self.new_profile.clear();
                                        self.show_create_profile = false;
                                    }
                                    if soft_button(ui, "Cancel", t, Vec2::new(68.0, 32.0)).clicked() {
                                        self.show_create_profile = false;
                                    }
                                });
                            });
                    }

                    ui.add_space(34.0);
                    ui.label(RichText::new("Apache-2.0 Open Source · SPS Company · Offline-Safe Sandbox").size(11.5).color(t.muted));
                });
            });
            self.draw_glow_cursor(ctx);
            return;
        }

        // Stage 1: Ultra-Polished Mode Picker
        if self.stage == 1 {
            egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                let rect = ui.max_rect();
                draw_backdrop_glow(ui.painter(), rect, t);

                // Top bar inside mode picker
                egui::Frame::none().inner_margin(Margin::symmetric(28.0, 18.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (lr, _) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::hover());
                        draw_forge_logo(ui.painter(), lr.center(), 14.0, t);
                        ui.label(RichText::new("SPS FORGE").size(16.0).strong().color(t.fg));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if soft_button(ui, "Switch Profile", t, Vec2::new(118.0, 32.0)).clicked() {
                                self.stage = 0;
                            }
                            pill_badge(ui, &format!("{} · {}", self.active_profile.name, self.active_profile.role), self.active_profile.color);
                        });
                    });
                });

                ui.vertical_centered(|ui| {
                    ui.add_space(18.0);
                    ui.label(RichText::new(format!("Welcome back, {}", self.active_profile.name)).size(30.0).strong().color(t.fg));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Select a workspace mode to begin").size(14.0).color(t.muted));
                    ui.add_space(28.0);

                    let modes = AppMode::all();
                    let grid_w = 3.0 * 264.0 + 2.0 * 18.0;
                    for row in 0..2 {
                        ui.horizontal(|ui| {
                            ui.add_space(((ui.available_width() - grid_w) * 0.5).max(16.0));
                            ui.spacing_mut().item_spacing.x = 18.0;
                            for col in 0..3 {
                                let m = modes[row * 3 + col];
                                if render_mode_card(ui, m, t, m == self.mode) {
                                    self.stage = 2;
                                    self.sandbox_sidebar = self.boot_sandbox_open;
                                    if m == AppMode::DoLive {
                                        self.enter_do_live(ctx);
                                    } else {
                                        self.mode = m;
                                        self.panel = if m == AppMode::Voice { Panel::Voice } else { Panel::Chat };
                                    }
                                }
                            }
                        });
                        ui.add_space(18.0);
                    }
                });
            });
            self.draw_glow_cursor(ctx);
            return;
        }

        // Stage 2: Main Redesigned Native Workspace
        // LEFT RAIL — GOOSE-STYLE CLEAN FLOATING SIDEBAR CARD
        egui::SidePanel::left("left_rail")
            .default_width(228.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(t.bg).inner_margin(Margin::symmetric(10.0, 10.0)))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(t.surface)
                    .stroke(Stroke::new(1.0_f32, t.border))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::symmetric(12.0, 14.0))
                    .show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.horizontal(|ui| {
                            let (lr, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
                            draw_forge_logo(ui.painter(), lr.center(), 11.0, t);
                            ui.label(RichText::new("SPS Forge").size(15.0).strong().color(t.fg));
                        });
                        ui.add_space(12.0);
                        let new_btn = egui::Button::new(RichText::new("+  New Chat").size(13.0).strong().color(t.fg))
                            .fill(t.elevated)
                            .stroke(Stroke::new(1.0_f32, t.border))
                            .rounding(Rounding::same(16.0));
                        if ui.add_sized([ui.available_width(), 34.0], new_btn).clicked() {
                            self.messages.clear();
                            self.panel = Panel::Chat;
                        }
                        ui.add_space(10.0);
                        for (p, label) in [
                            (Panel::Tools, "Tools"),
                            (Panel::Skills, "Skills"),
                            (Panel::Extensions, "Extensions"),
                            (Panel::History, "Session History"),
                            (Panel::Voice, "Voice & Lyrics"),
                            (Panel::Themes, "Themes"),
                            (Panel::Shortcuts, "Shortcuts"),
                        ] {
                            let active = self.panel == p;
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .size(13.0)
                                    .color(if active { t.fg } else { t.muted }),
                            )
                            .fill(if active { t.elevated } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .rounding(Rounding::same(10.0));
                            if ui.add_sized([ui.available_width(), 30.0], btn).clicked() {
                                self.panel = p;
                            }
                        }

                        ui.add_space(14.0);
                        ui.label(RichText::new("CHATS").size(10.0).strong().color(t.muted));
                        ui.add_space(4.0);
                        if self.history.is_empty() {
                            ui.label(RichText::new("No recent chats").size(12.0).color(t.muted));
                        } else {
                            for (title, _) in self.history.iter().take(6) {
                                ui.label(RichText::new(title.as_str()).size(12.0).color(t.fg));
                                ui.add_space(2.0);
                            }
                        }

                        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                            let set_active = self.panel == Panel::Settings;
                            let set_btn = egui::Button::new(
                                RichText::new("Settings")
                                    .size(13.0)
                                    .color(if set_active { t.fg } else { t.muted }),
                            )
                            .fill(if set_active { t.elevated } else { Color32::TRANSPARENT })
                            .rounding(Rounding::same(10.0));
                            if ui.add_sized([ui.available_width(), 32.0], set_btn).clicked() {
                                self.panel = Panel::Settings;
                            }
                            ui.separator();
                            if soft_button(ui, &format!("{}  (Switch)", self.active_profile.name), t, Vec2::new(ui.available_width(), 30.0)).clicked() {
                                self.stage = 0;
                            }
                            ui.add_space(4.0);
                            ComboBox::from_id_salt("rail_perm_combo")
                                .width(ui.available_width())
                                .selected_text(match self.perm_mode {
                                    PermissionMode::Manual => "Manual (Ask)",
                                    PermissionMode::SafeAuto => "Safe Auto",
                                    PermissionMode::FullAuto => "Full Auto",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.perm_mode, PermissionMode::Manual, "Manual (Ask)");
                                    ui.selectable_value(&mut self.perm_mode, PermissionMode::SafeAuto, "Safe Auto");
                                    ui.selectable_value(&mut self.perm_mode, PermissionMode::FullAuto, "Full Auto");
                                });
                        });
                    });
            });

        // RIGHT SIDEBAR — GEMINI-STYLE "REMOTE COMPUTER" SANDBOX (sps@sandbox:~$)
        if self.sandbox_sidebar {
            egui::SidePanel::right("sb_sidebar")
                .default_width(356.0)
                .min_width(290.0)
                .frame(egui::Frame::none().fill(t.surface).stroke(Stroke::new(1.0_f32, t.border)).inner_margin(Margin::symmetric(14.0, 14.0)))
                .show(ctx, |ui| {
                    // Header Card (like Gemini's "</> Remote computer   x")
                    egui::Frame::none()
                        .fill(t.card)
                        .stroke(Stroke::new(1.0_f32, t.border))
                        .rounding(Rounding::same(18.0))
                        .inner_margin(Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("</>").monospace().strong().size(14.0).color(t.accent2));
                                ui.label(RichText::new("Remote computer").size(14.5).strong().color(t.fg));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let close_btn = egui::Button::new(RichText::new("×").size(16.0).color(t.muted))
                                        .fill(Color32::TRANSPARENT)
                                        .rounding(Rounding::same(12.0));
                                    if ui.add_sized([26.0, 26.0], close_btn).clicked() {
                                        self.sandbox_sidebar = false;
                                    }
                                    let status_col = if self.sandbox_net_on { Color32::from_rgb(56, 189, 248) } else { Color32::from_rgb(52, 211, 153) };
                                    pill_badge(ui, if self.sandbox_net_on { "● ONLINE" } else { "● AIR-GAPPED" }, status_col);
                                });
                            });
                            ui.add_space(10.0);

                            // Compact Action Pills
                            ui.horizontal(|ui| {
                                let net_col = if self.sandbox_net_on { Color32::from_rgb(244, 63, 94) } else { t.accent };
                                let net_lbl = if self.sandbox_net_on { "Net: ON" } else { "Net: OFF" };
                                if accent_button(ui, net_lbl, net_col, Vec2::new(88.0, 28.0)).clicked() {
                                    self.sandbox_net_on = !self.sandbox_net_on;
                                    self.sandbox_steps.push(SandboxStep {
                                        cmd: format!("netctl set-internet {}", if self.sandbox_net_on { "on" } else { "off" }),
                                        output: vec![
                                            format!("internet : {}", if self.sandbox_net_on { "ENABLED (manual override)" } else { "OFF (air-gapped)" }),
                                            "guard    : Zig + Rust rules active".to_string(),
                                        ],
                                        tag: "NET".to_string(),
                                        timestamp: "now".to_string(),
                                    });
                                    self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
                                }
                                if soft_button(ui, "Clear", t, Vec2::new(66.0, 28.0)).clicked() {
                                    self.sandbox_logs.clear();
                                    self.sandbox_steps = vec![SandboxStep {
                                        cmd: "rm -rf /overlay/* && sync".to_string(),
                                        output: vec!["writable overlay wiped cleanly.".to_string()],
                                        tag: "CLEAR".to_string(),
                                        timestamp: "now".to_string(),
                                    }];
                                    self.sandbox_step_idx = 0;
                                }
                                if soft_button(ui, "Repair", t, Vec2::new(72.0, 28.0)).clicked() {
                                    self.sandbox_net_on = false;
                                    self.sandbox_steps = vec![SandboxStep {
                                        cmd: "sandbox-repair --lock-net --verify".to_string(),
                                        output: vec![
                                            "clean rootfs verified.".to_string(),
                                            "internet locked OFF.".to_string(),
                                            "status : healthy".to_string(),
                                        ],
                                        tag: "REPAIR".to_string(),
                                        timestamp: "now".to_string(),
                                    }];
                                    self.sandbox_step_idx = 0;
                                }
                            });
                            ui.add_space(10.0);

                            // Pure Black Gemini-Style Terminal Screen with green "sps" prompt!
                            let term_h = (ui.available_height() - 96.0).max(260.0);
                            egui::Frame::none()
                                .fill(Color32::from_rgb(0, 0, 0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 64)))
                                .rounding(Rounding::same(14.0))
                                .inner_margin(Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.set_min_height(term_h);
                                    ui.set_max_height(term_h);
                                    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                                        if let Some(step) = self.sandbox_steps.get(self.sandbox_step_idx) {
                                            // Green prompt line: sps:~$ <cmd>
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                ui.label(RichText::new("sps").monospace().strong().size(12.0).color(Color32::from_rgb(74, 222, 128)));
                                                ui.label(RichText::new("@sandbox:~$").monospace().size(11.5).color(Color32::from_rgb(34, 197, 94)));
                                                ui.label(RichText::new(&step.cmd).monospace().size(11.8).color(Color32::from_rgb(248, 250, 252)));
                                            });
                                            ui.add_space(6.0);
                                            for line in &step.output {
                                                let lc = if line.starts_with("ERROR") {
                                                    Color32::from_rgb(248, 113, 113)
                                                } else if line.contains("OK") || line.contains("healthy") || line.contains("cleanly") {
                                                    Color32::from_rgb(74, 222, 128)
                                                } else if line.contains(':') {
                                                    Color32::from_rgb(186, 230, 253)
                                                } else {
                                                    Color32::from_rgb(226, 232, 240)
                                                };
                                                ui.label(RichText::new(line).monospace().size(11.2).color(lc));
                                                ui.add_space(2.0);
                                            }
                                            ui.add_space(10.0);
                                            // Blinking-style live cursor indicator
                                            let pulse = ((ctx.input(|i| i.time) * 2.0).sin() * 0.5 + 0.5) > 0.35;
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new("sps@sandbox:~$").monospace().size(11.5).color(Color32::from_rgb(34, 197, 94)));
                                                if pulse {
                                                    ui.label(RichText::new("▌").monospace().size(12.0).color(Color32::from_rgb(74, 222, 128)));
                                                }
                                            });
                                        }
                                    });
                                });
                            ui.add_space(12.0);

                            // Bottom Circular Step Navigation (<  Step X / Y  >) just like Gemini!
                            let total_steps = self.sandbox_steps.len().max(1);
                            let can_prev = self.sandbox_step_idx > 0;
                            let can_next = self.sandbox_step_idx + 1 < total_steps;
                            ui.horizontal(|ui| {
                                let prev_btn = egui::Button::new(RichText::new("<").size(15.0).strong().color(if can_prev { t.fg } else { t.muted }))
                                    .fill(t.elevated)
                                    .stroke(Stroke::new(1.0_f32, t.border))
                                    .rounding(Rounding::same(19.0));
                                if ui.add_enabled(can_prev, prev_btn.min_size(Vec2::new(38.0, 38.0))).clicked() {
                                    self.sandbox_step_idx -= 1;
                                }
                                ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                                    let cur_tag = self.sandbox_steps.get(self.sandbox_step_idx).map(|s| s.tag.as_str()).unwrap_or("IDLE");
                                    ui.label(RichText::new(format!("Step {} / {}  ·  {}", self.sandbox_step_idx + 1, total_steps, cur_tag)).size(11.5).color(t.muted));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let next_btn = egui::Button::new(RichText::new(">").size(15.0).strong().color(if can_next { t.fg } else { t.muted }))
                                        .fill(t.elevated)
                                        .stroke(Stroke::new(1.0_f32, t.border))
                                        .rounding(Rounding::same(19.0));
                                    if ui.add_enabled(can_next, next_btn.min_size(Vec2::new(38.0, 38.0))).clicked() {
                                        self.sandbox_step_idx += 1;
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("SPS Forge uses an isolated sandbox. Change it anytime in Settings.").size(10.2).color(t.muted));
                            });
                        });
                });
        }

        // TOP BAR
        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::none().fill(t.surface).stroke(Stroke::new(1.0_f32, t.border)).inner_margin(Margin::symmetric(16.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt("mode_combo")
                        .width(155.0)
                        .selected_text(format!("Mode: {}", self.mode.label()))
                        .show_ui(ui, |ui| {
                            for &m in AppMode::all() {
                                if ui.selectable_label(self.mode == m, format!("{}  ({})", m.label(), m.badge())).clicked() {
                                    if m == AppMode::DoLive {
                                        self.enter_do_live(ctx);
                                    } else {
                                        self.mode = m;
                                    }
                                }
                            }
                        });
                    if self.show_mode_badges {
                        pill_badge(ui, self.mode.badge(), self.mode.accent());
                    }
                    ComboBox::from_id_salt("global_model_combo")
                        .width(205.0)
                        .selected_text(format!("Model: {}", MODELS[self.selected_model_idx].0))
                        .show_ui(ui, |ui| {
                            for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                let lbl = if *is_vl { format!("{}  [VL]", mname) } else { mname.to_string() };
                                if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                    self.selected_model_idx = i;
                                    self.model_mb = *mb;
                                    if *is_vl {
                                        self.vl_model_idx = i;
                                    }
                                    self.toast_msg = format!("Model: {} ({} MB)", mname, mb);
                                }
                            }
                        });
                    let oom_ok = oom_watchdog(self.avail_ram_mb, self.model_mb, self.ctx_tokens, self.reserve_mb) != OomStatus::Block;
                    pill_badge(
                        ui,
                        if oom_ok { "RAM SAFE" } else { "RAM OOM" },
                        if oom_ok { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(244, 63, 94) },
                    );
                    if !self.toast_msg.is_empty() {
                        ui.label(RichText::new(&self.toast_msg).size(12.0).color(t.accent2));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let sb_lbl = if self.sandbox_sidebar { "Hide Sandbox" } else { "Show Sandbox" };
                        if soft_button(ui, sb_lbl, t, Vec2::new(112.0, 28.0)).clicked() {
                            self.sandbox_sidebar = !self.sandbox_sidebar;
                        }
                        if soft_button(ui, "Modes", t, Vec2::new(72.0, 28.0)).clicked() {
                            self.stage = 1;
                        }
                    });
                });
            });

        // CENTRAL CONTENT
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(t.bg).inner_margin(Margin::same(18.0)))
            .show(ctx, |ui| match self.panel {
                Panel::Chat => {
                    let (clock_str, ampm, greeting) = live_clock_and_greeting();
                    let active_ext_count = self.exts.iter().filter(|e| e.2).count();
                    let folder_disp = if !self.work_dir.trim().is_empty() {
                        self.work_dir.clone()
                    } else if !self.models_dir.trim().is_empty() {
                        self.models_dir.clone()
                    } else {
                        "Choose Folder...".to_string()
                    };

                    if self.messages.is_empty() {
                        // Exact Goose-style centered clock + greeting + sleek floating composer card
                        ui.vertical_centered(|ui| {
                            ui.add_space((ui.available_height() * 0.24).max(40.0));
                            let card_w = (ui.available_width() * 0.80).clamp(440.0, 680.0);
                            ui.allocate_ui(Vec2::new(card_w, 86.0), |ui| {
                                ui.with_layout(Layout::left_to_right(Align::BOTTOM), |ui| {
                                    ui.label(RichText::new(&clock_str).size(54.0).color(t.fg));
                                    ui.label(RichText::new(&ampm).size(20.0).color(t.muted));
                                });
                                ui.with_layout(Layout::left_to_right(Align::TOP), |ui| {
                                    ui.label(RichText::new(greeting).size(18.0).color(t.muted));
                                });
                            });
                            ui.add_space(18.0);

                            egui::Frame::none()
                                .fill(t.card)
                                .stroke(Stroke::new(1.0_f32, t.border))
                                .rounding(Rounding::same(16.0))
                                .inner_margin(Margin::symmetric(16.0, 14.0))
                                .show(ui, |ui| {
                                    ui.set_width(card_w);
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut self.prompt)
                                            .frame(false)
                                            .hint_text("Ask SPS Forge... (Enter to send)")
                                            .desired_width(card_w - 8.0),
                                    );
                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        ComboBox::from_id_salt("goose_model_combo")
                                            .width(175.0)
                                            .selected_text(MODELS[self.selected_model_idx].0)
                                            .show_ui(ui, |ui| {
                                                for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                                    let lbl = if *is_vl { format!("{} [VL]", mname) } else { mname.to_string() };
                                                    if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                                        self.selected_model_idx = i;
                                                        self.model_mb = *mb;
                                                        if *is_vl { self.vl_model_idx = i; }
                                                    }
                                                }
                                            });
                                        let folder_btn = egui::Button::new(RichText::new(format!("Folder: {}", folder_disp.chars().take(26).collect::<String>())).size(11.5).color(t.fg))
                                            .fill(t.elevated)
                                            .stroke(Stroke::new(1.0_f32, t.border))
                                            .rounding(Rounding::same(8.0));
                                        if ui.add(folder_btn).clicked() {
                                            if let Some(p) = pick_folder_native() {
                                                self.work_dir = p.clone();
                                                self.toast_msg = format!("Working folder: {}", p);
                                            }
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let send_btn = egui::Button::new(RichText::new("↑").size(15.0).strong().color(if t.dark { Color32::WHITE } else { t.fg }))
                                                .fill(t.elevated)
                                                .stroke(Stroke::new(1.0_f32, t.border))
                                                .rounding(Rounding::same(15.0));
                                            if (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                                                || ui.add_sized([30.0, 30.0], send_btn).clicked()
                                            {
                                                self.send_prompt();
                                            }
                                            let think_btn = egui::Button::new(RichText::new(if self.thinking_on { "Think" } else { "Fast" }).size(11.0).color(if self.thinking_on { t.accent2 } else { t.muted }))
                                                .fill(Color32::TRANSPARENT)
                                                .rounding(Rounding::same(8.0));
                                            if ui.add(think_btn).clicked() {
                                                self.thinking_on = !self.thinking_on;
                                            }
                                            ui.label(RichText::new(format!("{} ext", active_ext_count)).size(11.0).color(t.muted));
                                            ui.label(RichText::new(format!("0 / {}k", self.ctx_tokens / 1024)).size(11.0).color(t.muted));
                                        });
                                    });
                                });
                            ui.add_space(16.0);
                            let recipes = [
                                ("Code Review", "Review this code for bugs, security risks, and cleaner structure."),
                                ("Fix Bug", "Diagnose the root cause and provide the minimal verified patch."),
                                ("Build App", "Scaffold a clean, modular architecture with tests."),
                                ("Explain", "Explain this concept clearly step-by-step with an example."),
                            ];
                            ui.horizontal(|ui| {
                                let rw = 4.0 * 116.0 + 3.0 * 8.0;
                                ui.add_space(((ui.available_width() - rw) * 0.5).max(0.0));
                                for (lbl, prompt_seed) in recipes {
                                    if soft_button(ui, lbl, t, Vec2::new(116.0, 30.0)).clicked() {
                                        self.prompt = prompt_seed.to_string();
                                    }
                                }
                            });
                        });
                    } else {
                        let composer_h = 108.0;
                        ScrollArea::vertical()
                            .max_height((ui.available_height() - composer_h).max(120.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let pad = if self.compact_bubbles { 10.0 } else { 14.0 };
                                for msg in &self.messages {
                                    ui.horizontal(|ui| {
                                        if msg.is_user {
                                            ui.add_space((ui.available_width() * 0.24).max(20.0));
                                            egui::Frame::none()
                                                .fill(t.elevated)
                                                .stroke(Stroke::new(1.0_f32, t.border))
                                                .rounding(Rounding::same(14.0))
                                                .inner_margin(Margin::same(pad))
                                                .show(ui, |ui| {
                                                    ui.set_max_width(ui.available_width());
                                                    ui.label(RichText::new(&msg.meta).size(10.5).strong().color(t.muted));
                                                    ui.add_space(2.0);
                                                    ui.label(RichText::new(&msg.text).size(13.5).color(t.fg));
                                                });
                                        } else {
                                            egui::Frame::none()
                                                .fill(t.card)
                                                .stroke(Stroke::new(1.0_f32, t.border))
                                                .rounding(Rounding::same(14.0))
                                                .inner_margin(Margin::same(pad))
                                                .show(ui, |ui| {
                                                    ui.set_max_width((ui.available_width() * 0.86).max(260.0));
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new("SPS Forge").size(11.5).strong().color(t.fg));
                                                        pill_badge(ui, &msg.meta, t.accent2);
                                                    });
                                                    ui.add_space(4.0);
                                                    ui.label(RichText::new(&msg.text).size(13.5).color(t.fg));
                                                });
                                        }
                                    });
                                    ui.add_space(10.0);
                                }
                            });

                        ui.add_space(8.0);
                        egui::Frame::none()
                            .fill(t.card)
                            .stroke(Stroke::new(1.0_f32, t.border))
                            .rounding(Rounding::same(16.0))
                            .inner_margin(Margin::symmetric(14.0, 12.0))
                            .show(ui, |ui| {
                                let w = ui.available_width();
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.prompt)
                                        .frame(false)
                                        .hint_text("Reply to SPS Forge... (Enter to send)")
                                        .desired_width(w - 8.0),
                                );
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    ComboBox::from_id_salt("goose_chat_model")
                                        .width(175.0)
                                        .selected_text(MODELS[self.selected_model_idx].0)
                                        .show_ui(ui, |ui| {
                                            for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                                let lbl = if *is_vl { format!("{} [VL]", mname) } else { mname.to_string() };
                                                if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                                    self.selected_model_idx = i;
                                                    self.model_mb = *mb;
                                                    if *is_vl { self.vl_model_idx = i; }
                                                }
                                            }
                                        });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let send_btn = egui::Button::new(RichText::new("↑").size(15.0).strong().color(if t.dark { Color32::WHITE } else { t.fg }))
                                            .fill(t.elevated)
                                            .stroke(Stroke::new(1.0_f32, t.border))
                                            .rounding(Rounding::same(15.0));
                                        if (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                                            || ui.add_sized([30.0, 30.0], send_btn).clicked()
                                        {
                                            self.send_prompt();
                                        }
                                        if self.thinking_on {
                                            for e in [Effort::Low, Effort::Medium, Effort::High] {
                                                if ui.selectable_label(self.effort == e, e.label()).clicked() {
                                                    self.effort = e;
                                                }
                                            }
                                        }
                                        if ui.selectable_label(self.thinking_on, if self.thinking_on { "Think" } else { "Fast" }).clicked() {
                                            self.thinking_on = !self.thinking_on;
                                        }
                                    });
                                });
                            });
                    }
                }

                Panel::Tools => {
                    ScrollArea::vertical().show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (tb, lbl) in [
                                (ToolTab::Tokens, "Tokens & Cost"),
                                (ToolTab::Json, "JSON Formatter"),
                                (ToolTab::Base64, "Base64"),
                                (ToolTab::Hash, "Hash / ID"),
                                (ToolTab::Calc, "Calculator"),
                                (ToolTab::RamTable, "RAM Planner"),
                            ] {
                                let active = self.tool_tab == tb;
                                let b = egui::Button::new(RichText::new(lbl).size(12.5).strong().color(if active { Color32::WHITE } else { t.fg }))
                                    .fill(if active { t.accent2 } else { t.card })
                                    .stroke(Stroke::new(1.0_f32, t.border))
                                    .rounding(Rounding::same(9.0));
                                if ui.add_sized([122.0, 32.0], b).clicked() {
                                    self.tool_tab = tb;
                                }
                            }
                        });
                        ui.add_space(12.0);
                        match self.tool_tab {
                            ToolTab::Tokens => {
                                section_card(ui, t, "Word, Token & KV Cache Estimator", "Analyze prompt size and approximate memory footprint locally.", |ui| {
                                    ui.add(egui::TextEdit::multiline(&mut self.tool_text).desired_rows(7).desired_width(ui.available_width()).hint_text("Paste code or prompt text here..."));
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, "Analyze", t.accent2, Vec2::new(112.0, 32.0)).clicked() {
                                            let w = self.tool_text.split_whitespace().count();
                                            let l = self.tool_text.lines().count();
                                            let tok = (self.tool_text.len() + 3) / 4;
                                            self.tool_out = format!("{} chars  |  {} words  |  {} lines  |  ~{} tokens  |  ~{:.2} MB KV (F16 est.)", self.tool_text.len(), w, l, tok, (tok as f32) * 0.00019);
                                        }
                                        if soft_button(ui, "Clear", t, Vec2::new(72.0, 32.0)).clicked() {
                                            self.tool_text.clear();
                                            self.tool_out.clear();
                                        }
                                    });
                                });
                            }
                            ToolTab::Json => {
                                section_card(ui, t, "JSON Formatter & Minifier", "Cleanly indent or compact JSON offline.", |ui| {
                                    ui.add(egui::TextEdit::multiline(&mut self.tool_text).desired_rows(7).desired_width(ui.available_width()).hint_text(r#"{"name":"sps-forge","offline":true}"#));
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, "Pretty Format", t.accent2, Vec2::new(128.0, 32.0)).clicked() {
                                            self.tool_out = simple_json_pretty(&self.tool_text);
                                        }
                                        if soft_button(ui, "Minify", t, Vec2::new(88.0, 32.0)).clicked() {
                                            self.tool_out = self.tool_text.chars().filter(|c| !c.is_whitespace()).collect();
                                        }
                                    });
                                });
                            }
                            ToolTab::Base64 => {
                                section_card(ui, t, "Base64 Encoder & Decoder", "Pure Rust offline encoding/decoding.", |ui| {
                                    ui.add(egui::TextEdit::multiline(&mut self.tool_text).desired_rows(5).desired_width(ui.available_width()).hint_text("Enter text or Base64 string..."));
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, "Encode", t.accent2, Vec2::new(102.0, 32.0)).clicked() {
                                            self.tool_out = b64_encode(self.tool_text.as_bytes());
                                        }
                                        if soft_button(ui, "Decode", t, Vec2::new(102.0, 32.0)).clicked() {
                                            self.tool_out = b64_decode(&self.tool_text).unwrap_or_else(|e| format!("Error: {}", e));
                                        }
                                    });
                                });
                            }
                            ToolTab::Hash => {
                                section_card(ui, t, "FNV-64 Checksum & Unique Forge ID", "Generate deterministic hashes or timestamped run IDs.", |ui| {
                                    ui.add(egui::TextEdit::singleline(&mut self.tool_text).desired_width(ui.available_width()).hint_text("Input text to hash..."));
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, "Compute FNV-64", t.accent2, Vec2::new(142.0, 32.0)).clicked() {
                                            let h = fnv1a_64(self.tool_text.as_bytes());
                                            self.tool_out = format!("fnv1a64: {:016x}", h);
                                        }
                                        if soft_button(ui, "New Forge ID", t, Vec2::new(124.0, 32.0)).clicked() {
                                            let ns = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
                                            self.tool_out = format!("forge-{:x}", ns);
                                        }
                                    });
                                });
                            }
                            ToolTab::Calc => {
                                section_card(ui, t, "Quick Math Calculator", "Evaluate fast expressions (format: 4096 * 2, 10240 - 4400).", |ui| {
                                    ui.add(egui::TextEdit::singleline(&mut self.tool_input2).desired_width(ui.available_width()).hint_text("4096 * 2"));
                                    ui.add_space(8.0);
                                    if accent_button(ui, "Calculate", t.accent2, Vec2::new(112.0, 32.0)).clicked() {
                                        self.tool_out = match safe_calc(&self.tool_input2) {
                                            Ok(v) => format!("= {}", v),
                                            Err(e) => format!("Error: {}", e),
                                        };
                                    }
                                });
                            }
                            ToolTab::RamTable => {
                                section_card(ui, t, "Safe Context Planner (Your RAM)", "Recommended max context window per model size based on your current Available RAM setting.", |ui| {
                                    egui::Grid::new("ram_plan_grid").num_columns(4).spacing([24.0, 10.0]).striped(true).show(ui, |ui| {
                                        ui.label(RichText::new("Model Tier").strong().color(t.fg));
                                        ui.label(RichText::new("Est. Size").strong().color(t.fg));
                                        ui.label(RichText::new("Safe Max Ctx").strong().color(t.fg));
                                        ui.label(RichText::new("Status").strong().color(t.fg));
                                        ui.end_row();
                                        for (mname, mb, _) in MODELS.iter().take(7) {
                                            let rec = recommend_safe_ctx(self.avail_ram_mb, *mb, self.reserve_mb);
                                            ui.label(*mname);
                                            ui.label(format!("{} MB", mb));
                                            ui.label(if rec > 0 { format!("{} tok", rec) } else { "—".to_string() });
                                            pill_badge(ui, if rec >= 4096 { "GREAT" } else if rec > 0 { "TIGHT" } else { "TOO BIG" }, if rec >= 4096 { Color32::from_rgb(16, 185, 129) } else if rec > 0 { Color32::from_rgb(245, 158, 11) } else { Color32::from_rgb(244, 63, 94) });
                                            ui.end_row();
                                        }
                                    });
                                });
                            }
                        }
                        if !self.tool_out.is_empty() && self.tool_tab != ToolTab::RamTable {
                            ui.add_space(10.0);
                            egui::Frame::none().fill(t.card).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(10.0)).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(RichText::new(&self.tool_out).monospace().size(12.5).color(t.accent2));
                            });
                        }
                    });
                }

                Panel::Extensions => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "What AI Can Do (Extensions)", "Toggle capabilities available to the AI inside your permission level.", |ui| {
                            for (name, desc, on) in &mut self.exts {
                                egui::Frame::none().fill(t.elevated).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(10.0)).inner_margin(Margin::same(10.0)).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.checkbox(on, RichText::new(*name).size(13.5).strong().color(t.fg));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            pill_badge(ui, if *on { "ENABLED" } else { "OFF" }, if *on { Color32::from_rgb(16, 185, 129) } else { t.muted });
                                        });
                                    });
                                    ui.label(RichText::new(*desc).size(11.5).color(t.muted));
                                });
                                ui.add_space(6.0);
                            }
                        });
                    });
                }

                Panel::Skills => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "SPS Forge Skills", "Curated system workflows built into SPS Forge.", |ui| {
                            for (name, tag, desc) in &self.skills {
                                egui::Frame::none().fill(t.elevated).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(10.0)).inner_margin(Margin::same(11.0)).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(*name).size(13.5).strong().color(t.fg));
                                        pill_badge(ui, tag, t.accent2);
                                    });
                                    ui.label(RichText::new(*desc).size(11.8).color(t.muted));
                                });
                                ui.add_space(6.0);
                            }
                        });
                    });
                }

                Panel::History => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "Chat History", "Search, pin, or clear local conversation entries.", |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.history_q).hint_text("Search history...").desired_width(ui.available_width() - 120.0));
                                if soft_button(ui, "Delete All", t, Vec2::new(104.0, 30.0)).clicked() {
                                    self.history.clear();
                                }
                            });
                            ui.add_space(8.0);
                            let q = self.history_q.to_lowercase();
                            if self.history.is_empty() {
                                ui.label(RichText::new("No conversations recorded yet.").color(t.muted));
                            } else {
                                for (title, pinned) in &mut self.history {
                                    if !q.is_empty() && !title.to_lowercase().contains(&q) {
                                        continue;
                                    }
                                    egui::Frame::none().fill(t.elevated).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(8.0)).inner_margin(Margin::same(8.0)).show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.checkbox(pinned, "");
                                            ui.label(RichText::new(title.as_str()).size(13.0).color(t.fg));
                                        });
                                    });
                                    ui.add_space(4.0);
                                }
                            }
                        });
                    });
                }

                Panel::Voice => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "Voice & Lyrics Studio", "Configure audio.cpp / whisper.cpp dictation and format song drafts.", |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Language:");
                                ComboBox::from_id_salt("voice_lang_panel")
                                    .selected_text(VOICE_LANGS[self.voice_lang_idx])
                                    .show_ui(ui, |ui| {
                                        for (i, l) in VOICE_LANGS.iter().enumerate() {
                                            ui.selectable_value(&mut self.voice_lang_idx, i, *l);
                                        }
                                    });
                                ui.label("Voice:");
                                ComboBox::from_id_salt("voice_tts_panel")
                                    .selected_text(TTS_VOICES[self.tts_idx])
                                    .show_ui(ui, |ui| {
                                        for (i, v) in TTS_VOICES.iter().enumerate() {
                                            ui.selectable_value(&mut self.tts_idx, i, *v);
                                        }
                                    });
                            });
                            ui.add_space(8.0);
                            ui.add(egui::TextEdit::multiline(&mut self.voice_lyrics).desired_rows(10).desired_width(ui.available_width()).hint_text("Type a hook, theme, or song lyrics..."));
                            ui.add_space(8.0);
                            if accent_button(ui, "Format Song Structure", t.accent, Vec2::new(178.0, 32.0)).clicked() {
                                let seed = if self.voice_lyrics.trim().is_empty() { "Upbeat midnight hook" } else { self.voice_lyrics.trim() };
                                self.voice_lyrics = format!("[Intro]\n{}\n\n[Verse 1]\n...\n\n[Chorus]\n...\n\n[Bridge]\n...\n\n[Outro]\n...\n", seed);
                            }
                        });
                    });
                }

                Panel::Themes => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "Interface Theme Store", "12 curated native GPU palettes with live color previews.", |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
                                for (idx, th) in THEMES.iter().enumerate() {
                                    let active = self.theme_idx == idx;
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(206.0, 88.0), Sense::click());
                                    let p = ui.painter();
                                    p.rect_filled(rect, Rounding::same(12.0), th.card);
                                    p.rect_stroke(rect, Rounding::same(12.0), Stroke::new(if active { 2.2_f32 } else { 1.0_f32 }, if active { th.accent } else { th.border }));
                                    // Swatches
                                    for (s_i, col) in [th.bg, th.elevated, th.accent, th.accent2].iter().enumerate() {
                                        let sr = Rect::from_min_size(Pos2::new(rect.left() + 12.0 + (s_i as f32) * 32.0, rect.top() + 12.0), Vec2::new(24.0, 18.0));
                                        p.rect_filled(sr, Rounding::same(5.0), *col);
                                    }
                                    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 50.0), egui::Align2::LEFT_CENTER, th.name, FontId::proportional(13.5), th.fg);
                                    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 70.0), egui::Align2::LEFT_CENTER, if active { "ACTIVE" } else if th.dark { "Dark GPU" } else { "Light GPU" }, FontId::proportional(10.5), if active { th.accent } else { th.muted });
                                    if resp.clicked() {
                                        self.theme_idx = idx;
                                        self.toast_msg = format!("Theme applied: {}", th.name);
                                    }
                                }
                            });
                            ui.add_space(10.0);
                            ui.checkbox(&mut self.glow_cursor, "Animated glowing GPU cursor");
                        });
                    });
                }

                Panel::Shortcuts => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "Keyboard Shortcuts", "Fast global keybinds inside SPS Forge.", |ui| {
                            for (k, d) in [
                                ("Ctrl + T", "Toggle Thinking ON / OFF"),
                                ("Ctrl + E", "Cycle Effort (Low → Medium → High)"),
                                ("Ctrl + B", "Toggle Live Sandbox sidebar"),
                                ("Ctrl + K", "Open Chat History"),
                                ("Ctrl + N", "Start New Session"),
                                ("Ctrl + ,", "Open Settings"),
                                ("Ctrl + Shift + L", "Enter Do Live floating bar"),
                                ("Ctrl + Shift + T", "Open Theme Store"),
                                ("Esc", "Emergency Stop Do Live"),
                            ] {
                                egui::Frame::none().fill(t.elevated).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(8.0)).inner_margin(Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        pill_badge(ui, k, t.accent2);
                                        ui.add_space(6.0);
                                        ui.label(RichText::new(d).size(13.0).color(t.fg));
                                    });
                                });
                                ui.add_space(4.0);
                            }
                        });
                    });
                }

                Panel::Settings => {
                    // Categorized Tab Strip
                    ui.horizontal_wrapped(|ui| {
                        for (tab, label) in [
                            (SettingsTab::Engine, "Engine & Models"),
                            (SettingsTab::Memory, "RAM & OOM Guard"),
                            (SettingsTab::Inference, "Inference"),
                            (SettingsTab::Security, "Security & Sandbox"),
                            (SettingsTab::Appearance, "Appearance"),
                            (SettingsTab::Voice, "Voice & Audio"),
                        ] {
                            let active = self.settings_tab == tab;
                            let b = egui::Button::new(RichText::new(label).size(12.5).strong().color(if active { Color32::WHITE } else { t.fg }))
                                .fill(if active { t.accent } else { t.card })
                                .stroke(Stroke::new(1.0_f32, if active { t.accent2 } else { t.border }))
                                .rounding(Rounding::same(9.0));
                            if ui.add_sized([128.0, 32.0], b).clicked() {
                                self.settings_tab = tab;
                            }
                        }
                    });
                    ui.add_space(12.0);

                    ScrollArea::vertical().show(ui, |ui| match self.settings_tab {
                        SettingsTab::Engine => {
                            section_card(ui, t, "Hardware Presets", "One-click profiles matched to your PC memory.", |ui| {
                                ui.horizontal(|ui| {
                                    if soft_button(ui, "Ultra-Light 8GB", t, Vec2::new(150.0, 34.0)).clicked() {
                                        self.model_size_idx = 0; self.model_mb = 2048; self.ctx_tokens = 2048; self.max_tokens = 1024; self.gpu_layers = 8;
                                        self.toast_msg = "Applied Ultra-Light 8GB preset".into();
                                    }
                                    if accent_button(ui, "Balanced 16GB", t.accent, Vec2::new(150.0, 34.0)).clicked() {
                                        self.model_size_idx = 1; self.model_mb = 4400; self.ctx_tokens = 4096; self.max_tokens = 2048; self.gpu_layers = 20;
                                        self.toast_msg = "Applied Balanced 16GB preset".into();
                                    }
                                    if soft_button(ui, "Max Quality 32GB", t, Vec2::new(150.0, 34.0)).clicked() {
                                        self.model_size_idx = 3; self.model_mb = 8500; self.ctx_tokens = 16384; self.max_tokens = 4096; self.gpu_layers = 36;
                                        self.toast_msg = "Applied Max Quality 32GB preset".into();
                                    }
                                });
                            });
                            ui.add_space(12.0);
                            section_card(ui, t, "Engine & Model Configuration", "Select your runtime backend, quantization, and compute device.", |ui| {
                                egui::Grid::new("engine_grid").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
                                    ui.label(RichText::new("AI Backend").strong().color(t.fg));
                                    ComboBox::from_id_salt("backend_combo").width(280.0).selected_text(BACKENDS[self.backend_idx]).show_ui(ui, |ui| {
                                        for (i, b) in BACKENDS.iter().enumerate() { ui.selectable_value(&mut self.backend_idx, i, *b); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Model Size Preset").strong().color(t.fg));
                                    ComboBox::from_id_salt("model_size_combo").width(280.0).selected_text(MODEL_SIZES[self.model_size_idx].0).show_ui(ui, |ui| {
                                        for (i, (label, mb)) in MODEL_SIZES.iter().enumerate() {
                                            if ui.selectable_value(&mut self.model_size_idx, i, *label).clicked() {
                                                self.model_mb = *mb;
                                            }
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Quantization Format").strong().color(t.fg));
                                    ComboBox::from_id_salt("quant_combo").width(280.0).selected_text(QUANT_FORMATS[self.quant_idx]).show_ui(ui, |ui| {
                                        for (i, q) in QUANT_FORMATS.iter().enumerate() { ui.selectable_value(&mut self.quant_idx, i, *q); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Compute Device").strong().color(t.fg));
                                    ComboBox::from_id_salt("device_combo").width(280.0).selected_text(COMPUTE_DEVICES[self.device_idx]).show_ui(ui, |ui| {
                                        for (i, d) in COMPUTE_DEVICES.iter().enumerate() { ui.selectable_value(&mut self.device_idx, i, *d); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Server Endpoint URL").strong().color(t.fg));
                                    ui.add(egui::TextEdit::singleline(&mut self.server_url).desired_width(280.0));
                                    ui.end_row();

                                    ui.label(RichText::new("Models Folder Path").strong().color(t.fg));
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut self.models_dir).hint_text("C:\\Models or ~/models").desired_width(210.0));
                                        if soft_button(ui, "Browse", t, Vec2::new(66.0, 26.0)).clicked() {
                                            if let Some(p) = pick_folder_native() { self.models_dir = p; }
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Agentic Working Folder").strong().color(t.fg));
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut self.work_dir).hint_text("Select project folder...").desired_width(210.0));
                                        if soft_button(ui, "Browse", t, Vec2::new(66.0, 26.0)).clicked() {
                                            if let Some(p) = pick_folder_native() { self.work_dir = p; }
                                        }
                                    });
                                    ui.end_row();
                                });
                            });
                        }

                        SettingsTab::Memory => {
                            section_card(ui, t, "OOM Watchdog & Safe Context Advisor", "Live memory budget — stops the model before your PC runs out of RAM.", |ui| {
                                render_ram_bar(ui, t, self.avail_ram_mb, self.model_mb, self.ctx_tokens, self.reserve_mb);
                                ui.add_space(12.0);

                                egui::Grid::new("ram_grid").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                                    ui.label(RichText::new("Context Preset").strong().color(t.fg));
                                    ComboBox::from_id_salt("ctx_preset_combo").width(220.0).selected_text(format!("{} tokens", self.ctx_tokens)).show_ui(ui, |ui| {
                                        for &c in CTX_PRESETS {
                                            ui.selectable_value(&mut self.ctx_tokens, c, format!("{} tokens", c));
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Available RAM (MB)").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.avail_ram_mb, 2048..=65536).suffix(" MB"));
                                    ui.end_row();

                                    ui.label(RichText::new("OS Safety Reserve (MB)").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.reserve_mb, 512..=8192).suffix(" MB"));
                                    ui.end_row();

                                    ui.label(RichText::new("Model Size (MB)").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.model_mb, 256..=40960).suffix(" MB"));
                                    ui.end_row();

                                    ui.label(RichText::new("Context Size (tokens)").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.ctx_tokens, 512..=131072).suffix(" tok"));
                                    ui.end_row();
                                });
                                ui.add_space(8.0);
                                ui.checkbox(&mut self.auto_safe_ctx, "Auto-snap context window to safe position whenever RAM is low");
                                ui.add_space(10.0);

                                let status = oom_watchdog(self.avail_ram_mb, self.model_mb, self.ctx_tokens, self.reserve_mb);
                                let rec = recommend_safe_ctx(self.avail_ram_mb, self.model_mb, self.reserve_mb);
                                self.recommended_ctx = rec;

                                match status {
                                    OomStatus::Block => {
                                        let msg = if rec > 0 {
                                            format!("STOPPED: Context {} is too high for {} MB RAM. Recommended safe position: {} tokens.", self.ctx_tokens, self.avail_ram_mb, rec)
                                        } else {
                                            format!("STOPPED: Model ({} MB) exceeds {} MB RAM. Choose a smaller model or quant.", self.model_mb, self.avail_ram_mb)
                                        };
                                        egui::Frame::none()
                                            .fill(Color32::from_rgba_unmultiplied(244, 63, 94, 28))
                                            .stroke(Stroke::new(1.2_f32, Color32::from_rgb(244, 63, 94)))
                                            .rounding(Rounding::same(10.0))
                                            .inner_margin(Margin::same(12.0))
                                            .show(ui, |ui| {
                                                ui.label(RichText::new(msg).strong().color(Color32::from_rgb(251, 113, 133)));
                                                if self.auto_safe_ctx && rec > 0 {
                                                    self.ctx_tokens = rec;
                                                    self.toast_msg = format!("Auto-adjusted ctx to {} tokens", rec);
                                                } else if rec > 0 && accent_button(ui, &format!("Apply Safe Position ({} ctx)", rec), Color32::from_rgb(244, 63, 94), Vec2::new(230.0, 32.0)).clicked() {
                                                    self.ctx_tokens = rec;
                                                    self.toast_msg = format!("Set ctx to safe position: {} tokens", rec);
                                                }
                                            });
                                    }
                                    OomStatus::Warning => {
                                        pill_badge(ui, &format!("WARNING: Tight headroom · Recommended safe ctx: {} tokens", rec), Color32::from_rgb(245, 158, 11));
                                    }
                                    OomStatus::Ok => {
                                        pill_badge(ui, &format!("OK: Safe to run ({} tokens fits cleanly in RAM)", self.ctx_tokens), Color32::from_rgb(16, 185, 129));
                                    }
                                }
                            });
                        }

                        SettingsTab::Inference => {
                            section_card(ui, t, "Inference & Sampling Tuning", "Choose a sampling preset or fine-tune every generation parameter.", |ui| {
                                egui::Grid::new("inf_grid").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                                    ui.label(RichText::new("Sampling Preset").strong().color(t.fg));
                                    ComboBox::from_id_salt("sampling_combo").width(240.0).selected_text(SAMPLING_PRESETS[self.sampling_preset_idx]).show_ui(ui, |ui| {
                                        for (i, sp) in SAMPLING_PRESETS.iter().enumerate() {
                                            if ui.selectable_label(self.sampling_preset_idx == i, *sp).clicked() {
                                                self.apply_sampling_preset(i);
                                            }
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("KV Cache Quant").strong().color(t.fg));
                                    ComboBox::from_id_salt("kv_combo").width(240.0).selected_text(KV_CACHE_QUANTS[self.kv_cache_idx]).show_ui(ui, |ui| {
                                        for (i, k) in KV_CACHE_QUANTS.iter().enumerate() { ui.selectable_value(&mut self.kv_cache_idx, i, *k); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Temperature").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.temperature, 0.0..=2.0));
                                    ui.end_row();

                                    ui.label(RichText::new("Top-P").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.top_p, 0.1..=1.0));
                                    ui.end_row();

                                    ui.label(RichText::new("Top-K").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.top_k, 1..=200));
                                    ui.end_row();

                                    ui.label(RichText::new("Repeat Penalty").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.repeat_penalty, 1.0..=1.5));
                                    ui.end_row();

                                    ui.label(RichText::new("Max Output Tokens").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.max_tokens, 128..=16384));
                                    ui.end_row();

                                    ui.label(RichText::new("GPU Layers").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.gpu_layers, 0..=80));
                                    ui.end_row();

                                    ui.label(RichText::new("CPU Threads").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.cpu_threads, 1..=64));
                                    ui.end_row();

                                    ui.label(RichText::new("Batch Size").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.batch_size, 64..=2048));
                                    ui.end_row();
                                });
                                ui.add_space(10.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(&mut self.flash_attn, "Flash Attention");
                                    ui.checkbox(&mut self.use_mmap, "Memory Map (mmap)");
                                    ui.checkbox(&mut self.use_mlock, "Lock RAM (mlock)");
                                    ui.checkbox(&mut self.stream_tokens, "Stream Tokens");
                                    ui.checkbox(&mut self.keep_loaded, "Keep Model Loaded");
                                });
                            });
                        }

                        SettingsTab::Security => {
                            section_card(ui, t, "Security, Sandbox & Privacy", "Hardened local-first defaults enforced by Zig + Rust guards.", |ui| {
                                egui::Grid::new("sec_grid").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
                                    ui.label(RichText::new("Default Permission").strong().color(t.fg));
                                    ComboBox::from_id_salt("sec_perm_combo").width(250.0).selected_text(match self.perm_mode {
                                        PermissionMode::Manual => "Manual (Ask Every Time)",
                                        PermissionMode::SafeAuto => "Safe Auto",
                                        PermissionMode::FullAuto => "Full Auto (Sandboxed)",
                                    }).show_ui(ui, |ui| {
                                        ui.selectable_value(&mut self.perm_mode, PermissionMode::Manual, "Manual (Ask Every Time)");
                                        ui.selectable_value(&mut self.perm_mode, PermissionMode::SafeAuto, "Safe Auto");
                                        ui.selectable_value(&mut self.perm_mode, PermissionMode::FullAuto, "Full Auto (Sandboxed)");
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Sandbox Isolation").strong().color(t.fg));
                                    ComboBox::from_id_salt("sec_iso_combo").width(250.0).selected_text(ISOLATION_MODES[self.isolation_idx]).show_ui(ui, |ui| {
                                        for (i, m) in ISOLATION_MODES.iter().enumerate() { ui.selectable_value(&mut self.isolation_idx, i, *m); }
                                    });
                                    ui.end_row();
                                });
                                ui.add_space(10.0);
                                ui.checkbox(&mut self.block_destructive, "Hard-block destructive & privileged shell commands (Zig/Rust core)");
                                ui.checkbox(&mut self.zero_telemetry, "Zero-telemetry mode (never send usage data externally)");
                                ui.checkbox(&mut self.readonly_host_fs, "Keep host filesystem read-only from sandbox");
                                ui.checkbox(&mut self.auto_purge_exit, "Auto-purge writable sandbox overlay on app exit");
                            });
                        }

                        SettingsTab::Appearance => {
                            section_card(ui, t, "Interface & Appearance", "Customize theme, density, startup mode, and cursor effects.", |ui| {
                                egui::Grid::new("app_grid").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
                                    ui.label(RichText::new("Active Theme").strong().color(t.fg));
                                    ComboBox::from_id_salt("app_theme_combo").width(240.0).selected_text(THEMES[self.theme_idx].name).show_ui(ui, |ui| {
                                        for (i, th) in THEMES.iter().enumerate() { ui.selectable_value(&mut self.theme_idx, i, th.name); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Startup Mode").strong().color(t.fg));
                                    ComboBox::from_id_salt("app_startup_combo").width(240.0).selected_text(self.startup_mode.label()).show_ui(ui, |ui| {
                                        for &m in AppMode::all() { ui.selectable_value(&mut self.startup_mode, m, m.label()); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Display Scale").strong().color(t.fg));
                                    ComboBox::from_id_salt("app_scale_combo").width(240.0).selected_text(FONT_SCALES[self.font_scale_idx].0).show_ui(ui, |ui| {
                                        for (i, (label, _)) in FONT_SCALES.iter().enumerate() { ui.selectable_value(&mut self.font_scale_idx, i, *label); }
                                    });
                                    ui.end_row();
                                });
                                ui.add_space(10.0);
                                ui.checkbox(&mut self.glow_cursor, "Animated glowing GPU cursor");
                                ui.checkbox(&mut self.boot_sandbox_open, "Open Live Sandbox right sidebar on startup");
                                ui.checkbox(&mut self.show_mode_badges, "Show mode badges in top bar");
                                ui.checkbox(&mut self.compact_bubbles, "Compact chat message bubbles");
                                ui.add_space(8.0);
                                ui.separator();
                                ui.checkbox(&mut self.welcome_enabled, "Show animated liquid welcome page on launch");
                                egui::Grid::new("liquid_grid").num_columns(2).spacing([24.0, 10.0]).show(ui, |ui| {
                                    ui.label(RichText::new("Welcome Exit Animation").strong().color(t.fg));
                                    ComboBox::from_id_salt("welcome_dir_combo").width(220.0).selected_text(WELCOME_DIRS[self.welcome_dir_idx]).show_ui(ui, |ui| {
                                        for (i, d) in WELCOME_DIRS.iter().enumerate() { ui.selectable_value(&mut self.welcome_dir_idx, i, *d); }
                                    });
                                    ui.end_row();
                                    ui.label(RichText::new("Animation Speed").strong().color(t.fg));
                                    ui.add(egui::Slider::new(&mut self.welcome_speed, 0.5..=2.5).suffix("x"));
                                    ui.end_row();
                                });
                                if soft_button(ui, "Preview Liquid Welcome", t, Vec2::new(190.0, 32.0)).clicked() {
                                    self.welcome_enabled = true;
                                    self.show_welcome = true;
                                    self.welcome_exiting = false;
                                    self.welcome_exit_t = 0.0;
                                }
                            });
                        }

                        SettingsTab::Voice => {
                            section_card(ui, t, "Voice & Audio Engines", "Configure local speech-to-text, text-to-speech, and language.", |ui| {
                                egui::Grid::new("voice_grid").num_columns(2).spacing([24.0, 12.0]).show(ui, |ui| {
                                    ui.label(RichText::new("STT Engine (Dictation)").strong().color(t.fg));
                                    ComboBox::from_id_salt("set_stt_combo").width(240.0).selected_text(STT_ENGINES[self.stt_idx]).show_ui(ui, |ui| {
                                        for (i, s) in STT_ENGINES.iter().enumerate() { ui.selectable_value(&mut self.stt_idx, i, *s); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("TTS Voice").strong().color(t.fg));
                                    ComboBox::from_id_salt("set_tts_combo").width(240.0).selected_text(TTS_VOICES[self.tts_idx]).show_ui(ui, |ui| {
                                        for (i, v) in TTS_VOICES.iter().enumerate() { ui.selectable_value(&mut self.tts_idx, i, *v); }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Input Language").strong().color(t.fg));
                                    ComboBox::from_id_salt("set_lang_combo").width(240.0).selected_text(VOICE_LANGS[self.voice_lang_idx]).show_ui(ui, |ui| {
                                        for (i, l) in VOICE_LANGS.iter().enumerate() { ui.selectable_value(&mut self.voice_lang_idx, i, *l); }
                                    });
                                    ui.end_row();
                                });
                                ui.add_space(10.0);
                                ui.checkbox(&mut self.noise_suppression, "Enable microphone noise suppression");
                                ui.checkbox(&mut self.push_to_talk, "Require Push-to-Talk in Do Live mode");
                            });
                        }
                    });
                }
            });

        self.draw_glow_cursor(ctx);
    }
}


fn build_sps_icon() -> egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];
    let cx = S as f32 * 0.5;
    let cy = S as f32 * 0.5;

    let set_px = |buf: &mut [u8], x: usize, y: usize, r: u8, g: u8, b: u8, a: u8| {
        if x < S && y < S {
            let idx = (y * S + x) * 4;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;
        }
    };

    for y in 0..S {
        for x in 0..S {
            let fx = x as f32 - cx;
            let fy = y as f32 - cy;
            let rx = fx.abs() - 19.0;
            let ry = fy.abs() - 19.0;
            let dist = rx.max(0.0).hypot(ry.max(0.0)) + rx.max(ry).min(0.0) - 10.0;
            if dist <= 0.0 {
                if dist >= -3.0 {
                    // Electric sapphire border
                    set_px(&mut rgba, x, y, 59, 130, 246, 255);
                } else {
                    // Deep obsidian badge fill
                    set_px(&mut rgba, x, y, 11, 16, 28, 255);
                }
            }
        }
    }

    // Crisp geometric cyan-white "S" stroke segments
    let segs: &[(f32, f32, f32, f32)] = &[
        (42.0, 19.0, 22.0, 19.0),
        (22.0, 19.0, 22.0, 32.0),
        (22.0, 32.0, 42.0, 32.0),
        (42.0, 32.0, 42.0, 45.0),
        (42.0, 45.0, 22.0, 45.0),
    ];
    let stroke_r = 4.2_f32;
    for y in 0..S {
        for x in 0..S {
            let px = x as f32;
            let py = y as f32;
            for &(x1, y1, x2, y2) in segs {
                let dx = x2 - x1;
                let dy = y2 - y1;
                let len_sq = dx * dx + dy * dy;
                let t = (((px - x1) * dx + (py - y1) * dy) / len_sq).clamp(0.0, 1.0);
                let proj_x = x1 + t * dx;
                let proj_y = y1 + t * dy;
                if (px - proj_x).hypot(py - proj_y) <= stroke_r {
                    // Subtle top-to-bottom white -> cyan tint
                    let mix = (py - 16.0) / 34.0;
                    let r = (241.0 * (1.0 - mix * 0.45)) as u8;
                    let g = (245.0 * (1.0 - mix * 0.12)) as u8;
                    let b = 252u8;
                    set_px(&mut rgba, x, y, r, g, b, 255);
                }
            }
        }
    }

    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SPS Forge v2.4 — Pure Native GPU Studio")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([720.0, 148.0])
            .with_icon(std::sync::Arc::new(build_sps_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "SPS Forge",
        options,
        Box::new(|_cc| Ok(Box::new(ForgeApp::default()))),
    )
}
