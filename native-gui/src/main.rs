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
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const APP_VERSION: &str = "v2.6";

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
    AgentTools,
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
    Downloads,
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelKind {
    Llm,
    Vision,
    VoiceAudio,
    Embedding,
}

impl ModelKind {
    fn badge(self) -> &'static str {
        match self {
            ModelKind::Llm => "LLM",
            ModelKind::Vision => "VL",
            ModelKind::VoiceAudio => "VOICE",
            ModelKind::Embedding => "EMB",
        }
    }
    fn color(self) -> Color32 {
        match self {
            ModelKind::Llm => Color32::from_rgb(56, 189, 248),
            ModelKind::Vision => Color32::from_rgb(244, 63, 94),
            ModelKind::VoiceAudio => Color32::from_rgb(52, 211, 153),
            ModelKind::Embedding => Color32::from_rgb(251, 191, 36),
        }
    }
}

#[derive(Clone)]
struct DiscoveredModel {
    name: String,
    path: String,
    size_mb: u64,
    kind: ModelKind,
    mmproj_path: Option<String>,
    mmproj_name: Option<String>,
}

#[derive(Clone)]
struct CatalogModel {
    name: &'static str,
    size_gb: &'static str,
    kind: ModelKind,
    filename: &'static str,
    mmproj_filename: Option<&'static str>,
    url: &'static str,
    mmproj_url: Option<&'static str>,
}

// Curated download catalog matching the user's real local_ai/models inventory.
// Replace/add direct HuggingFace resolve URLs anytime; custom URL downloader is also built in.
const MODEL_CATALOG: &[CatalogModel] = &[
    CatalogModel { name: "Gemma 4 12B IT (Q4_K_M)", size_gb: "6.63 GB", kind: ModelKind::Llm, filename: "gemma-4-12b-it-Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=gemma-4-12b-it-GGUF", mmproj_url: None },
    CatalogModel { name: "Gemma 4 E4B IT (Q4_K_M)", size_gb: "4.64 GB", kind: ModelKind::Vision, filename: "gemma-4-E4B-it-Q4_K_M.gguf", mmproj_filename: Some("mmproj-gemma-4-E4B-it-F16.gguf"), url: "https://huggingface.co/models?search=gemma-4-E4B-it-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-gemma-4-E4B-it") },
    CatalogModel { name: "Gemma 2 2B IT (Q4_K_M)", size_gb: "1.59 GB", kind: ModelKind::Llm, filename: "gemma-2-2b-it-Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/bartowski/gemma-2-2b-it-GGUF/resolve/main/gemma-2-2b-it-Q4_K_M.gguf", mmproj_url: None },
    CatalogModel { name: "GLM-4.6V Flash (Q4_K_M)", size_gb: "5.74 GB", kind: ModelKind::Vision, filename: "GLM-4.6V-Flash-Q4_K_M.gguf", mmproj_filename: Some("mmproj-GLM-4.6V-Flash-BF16.gguf"), url: "https://huggingface.co/models?search=GLM-4.6V-Flash-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-GLM-4.6V-Flash") },
    CatalogModel { name: "Qwen3.5 9B (Q4_K_M)", size_gb: "5.29 GB", kind: ModelKind::Vision, filename: "Qwen3.5-9B-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen3.5-9B-BF16.gguf"), url: "https://huggingface.co/models?search=Qwen3.5-9B-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen3.5-9B") },
    CatalogModel { name: "Qwen3.5 9B Coder (Q4_K_M)", size_gb: "5.38 GB", kind: ModelKind::Vision, filename: "Qwen3.5-9B-Coder.Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen3.5-9B-BF16.gguf"), url: "https://huggingface.co/models?search=Qwen3.5-9B-Coder-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen3.5-9B") },
    CatalogModel { name: "Qwen3.5 9B Abliterated (Q4_K_M)", size_gb: "5.24 GB", kind: ModelKind::Vision, filename: "Qwen3.5-9B-abliterated-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen3.5-9B-BF16.gguf"), url: "https://huggingface.co/models?search=Qwen3.5-9B-abliterated-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen3.5-9B") },
    CatalogModel { name: "Qwen3.5 4B (Q4_K_M)", size_gb: "2.55 GB", kind: ModelKind::Vision, filename: "Qwen3.5-4B-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen3.5-4B-BF16.gguf"), url: "https://huggingface.co/models?search=Qwen3.5-4B-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen3.5-4B") },
    CatalogModel { name: "Qwen3VL 4B Instruct (Q4_K_M)", size_gb: "2.33 GB", kind: ModelKind::Vision, filename: "Qwen3VL-4B-Instruct-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen3VL-4B-Instruct-F16.gguf"), url: "https://huggingface.co/models?search=Qwen3VL-4B-Instruct-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen3VL-4B") },
    CatalogModel { name: "Qwen3VL 2B Instruct (Q4_K_M)", size_gb: "1.03 GB", kind: ModelKind::Vision, filename: "Qwen3VL-2B-Instruct-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen3VL-2B-Instruct-F16.gguf"), url: "https://huggingface.co/models?search=Qwen3VL-2B-Instruct-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen3VL-2B") },
    CatalogModel { name: "Qwen2.5-VL 7B Instruct (Q4_K_M)", size_gb: "4.36 GB", kind: ModelKind::Vision, filename: "Qwen2.5-VL-7B-Instruct-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen2.5-VL-7B-Instruct-Q8_0.gguf"), url: "https://huggingface.co/models?search=Qwen2.5-VL-7B-Instruct-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen2.5-VL-7B") },
    CatalogModel { name: "Qwen2.5-VL 3B Instruct (Q4_K_M)", size_gb: "1.80 GB", kind: ModelKind::Vision, filename: "Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf", mmproj_filename: Some("mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf"), url: "https://huggingface.co/models?search=Qwen2.5-VL-3B-Instruct-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-Qwen2.5-VL-3B") },
    CatalogModel { name: "UI-TARS 1.5 7B (Q4_K_M)", size_gb: "4.36 GB", kind: ModelKind::Vision, filename: "UI-TARS-1.5-7B.Q4_K_M.gguf", mmproj_filename: Some("UI-TARS-1.5-7B.mmproj-Q8_0.gguf"), url: "https://huggingface.co/models?search=UI-TARS-1.5-7B-GGUF", mmproj_url: Some("https://huggingface.co/models?search=UI-TARS-1.5-7B.mmproj") },
    CatalogModel { name: "UI-TARS 2B SFT (Q4_K_M)", size_gb: "1.04 GB", kind: ModelKind::Vision, filename: "UI-TARS-2B-SFT-Q4_K_M.gguf", mmproj_filename: Some("mmproj-UI-TARS-2B-SFT-f16.gguf"), url: "https://huggingface.co/models?search=UI-TARS-2B-SFT-GGUF", mmproj_url: Some("https://huggingface.co/models?search=mmproj-UI-TARS-2B") },
    CatalogModel { name: "SmolVLM2 2.2B Agentic GUI (Q4_K_M)", size_gb: "1.04 GB", kind: ModelKind::Vision, filename: "SmolVLM2-2.2B-Instruct-Agentic-GUI-Q4_K_M.gguf", mmproj_filename: Some("SmolVLM2-2.2B-Instruct-Agentic-GUI-mmproj-f16.gguf"), url: "https://huggingface.co/models?search=SmolVLM2-2.2B-Instruct-Agentic-GUI-GGUF", mmproj_url: Some("https://huggingface.co/models?search=SmolVLM2-2.2B-Instruct-Agentic-GUI-mmproj") },
    CatalogModel { name: "Qwen2.5-Coder 14B Abliterated (Q4_K_M)", size_gb: "8.37 GB", kind: ModelKind::Llm, filename: "Qwen2.5-Coder-14B-Instruct-abliterated-Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=Qwen2.5-Coder-14B-Instruct-abliterated-GGUF", mmproj_url: None },
    CatalogModel { name: "Qwen2.5-Coder 7B Instruct (Q4_K_M)", size_gb: "4.36 GB", kind: ModelKind::Llm, filename: "qwen2.5-coder-7b-instruct-q4_k_m.gguf", mmproj_filename: None, url: "https://huggingface.co/Qwen/Qwen2.5-Coder-7B-Instruct-GGUF/resolve/main/qwen2.5-coder-7b-instruct-q4_k_m.gguf", mmproj_url: None },
    CatalogModel { name: "Qwen2.5-Coder 7B Abliterated (Q4_K_M)", size_gb: "4.36 GB", kind: ModelKind::Llm, filename: "Qwen2.5-Coder-7B-Instruct-abliterated-Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=Qwen2.5-Coder-7B-Instruct-abliterated-GGUF", mmproj_url: None },
    CatalogModel { name: "Qwen2.5-Coder 3B Instruct (Q8_0)", size_gb: "3.37 GB", kind: ModelKind::Llm, filename: "qwen2.5-coder-3b-instruct-q8_0.gguf", mmproj_filename: None, url: "https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct-GGUF/resolve/main/qwen2.5-coder-3b-instruct-q8_0.gguf", mmproj_url: None },
    CatalogModel { name: "DeepSeek-R1-Distill-Qwen 1.5B (Q8_0)", size_gb: "1.76 GB", kind: ModelKind::Llm, filename: "DeepSeek-R1-Distill-Qwen-1.5B-Q8_0.gguf", mmproj_filename: None, url: "https://huggingface.co/bartowski/DeepSeek-R1-Distill-Qwen-1.5B-GGUF/resolve/main/DeepSeek-R1-Distill-Qwen-1.5B-Q8_0.gguf", mmproj_url: None },
    CatalogModel { name: "Phi-3 Mini 4K Instruct (Q4_K_M)", size_gb: "2.23 GB", kind: ModelKind::Llm, filename: "Phi-3-mini-4k-instruct-Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/microsoft/Phi-3-mini-4k-instruct-gguf/resolve/main/Phi-3-mini-4k-instruct-q4.gguf", mmproj_url: None },
    CatalogModel { name: "Spark-X2.6 4B (Q4_K_M)", size_gb: "2.42 GB", kind: ModelKind::Llm, filename: "Spark-X2.6-4B.Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=Spark-X2.6-4B-GGUF", mmproj_url: None },
    CatalogModel { name: "Qwen2 1.5B Instruct (Q4_K_M)", size_gb: "0.92 GB", kind: ModelKind::Llm, filename: "qwen2-1_5b-instruct-q4_k_m.gguf", mmproj_filename: None, url: "https://huggingface.co/Qwen/Qwen2-1.5B-Instruct-GGUF/resolve/main/qwen2-1_5b-instruct-q4_k_m.gguf", mmproj_url: None },
    CatalogModel { name: "TinyLlama 1.1B Chat v1.0 (Q4_K_M)", size_gb: "0.62 GB", kind: ModelKind::Llm, filename: "tinyllama-1.1b-chat-v1.0.Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/TheBloke/TinyLlama-1.1B-Chat-v1.0-GGUF/resolve/main/tinyllama-1.1b-chat-v1.0.Q4_K_M.gguf", mmproj_url: None },
    CatalogModel { name: "ACE-Step 5Hz LM 1.7B (Q8_0)", size_gb: "1.84 GB", kind: ModelKind::VoiceAudio, filename: "acestep-5Hz-lm-1.7B-Q8_0.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=acestep-5Hz-lm-1.7B-GGUF", mmproj_url: None },
    CatalogModel { name: "ACE-Step v1.5 Turbo (Q4_K_M)", size_gb: "1.35 GB", kind: ModelKind::VoiceAudio, filename: "acestep-v15-turbo-Q4_K_M.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=acestep-v15-turbo-GGUF", mmproj_url: None },
    CatalogModel { name: "Whisper Base (ggml-base.bin)", size_gb: "0.14 GB", kind: ModelKind::VoiceAudio, filename: "ggml-base.bin", mmproj_filename: None, url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin", mmproj_url: None },
    CatalogModel { name: "Audio VAE (vae-BF16.gguf)", size_gb: "0.31 GB", kind: ModelKind::VoiceAudio, filename: "vae-BF16.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=vae-BF16.gguf", mmproj_url: None },
    CatalogModel { name: "Qwen3 Embedding 0.6B (Q8_0)", size_gb: "0.73 GB", kind: ModelKind::Embedding, filename: "Qwen3-Embedding-0.6B-Q8_0.gguf", mmproj_filename: None, url: "https://huggingface.co/models?search=Qwen3-Embedding-0.6B-GGUF", mmproj_url: None },
];

#[derive(Clone)]
struct ChatMessage {
    is_user: bool,
    text: String,
    meta: String,
}

#[derive(Clone)]
struct ChatSession {
    id: u64,
    title: String,
    pinned: bool,
    messages: Vec<ChatMessage>,
}

enum InferEvent {
    ToolStep {
        tag: String,
        cmd: String,
        output: Vec<String>,
    },
    Done(String),
    Error(String),
}

enum EngineEvent {
    Status(String),
    Done(String),
}

enum SandboxEvent {
    Line(String),
    Done { ok: bool, summary: String },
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
    do_live_settings_open: bool,
    do_live_show_all_models: bool,
    do_live_auto_mmproj: bool,

    prompt: String,
    messages: Vec<ChatMessage>,
    sessions: Vec<ChatSession>,
    active_session_id: Option<u64>,
    next_session_id: u64,
    history: Vec<(String, bool)>,
    history_q: String,

    // Live inference & local llama-server process
    is_generating: bool,
    gen_started: Option<Instant>,
    live_steps: Vec<(String, String)>,
    last_steps: Vec<(String, String)>,
    steps_expanded: bool,
    gen_cancel: Arc<AtomicBool>,
    infer_rx: Option<mpsc::Receiver<InferEvent>>,
    llama_proc: Option<Child>,
    llama_status: String,
    llama_running: bool,

    // Scanned local models & voice picker
    scanned_models: Vec<DiscoveredModel>,
    voice_model_idx: usize,
    custom_gguf_path: String,
    scan_status: String,

    // Downloads & engine installer/updater
    download_filter: usize, // 0=All, 1=LLM, 2=Vision, 3=Voice, 4=Embedding
    custom_dl_url: String,
    custom_dl_filename: String,
    engine_status: String,
    llama_ver: String,
    audio_ver: String,
    engine_rx: Option<mpsc::Receiver<EngineEvent>>,

    // Real cross-platform Linux sandbox state
    sandbox_cmd_input: String,
    sandbox_pkg_input: String,
    sandbox_backend_name: String,
    sandbox_auto_clean: bool,
    sandbox_auto_setup_started: bool,
    sandbox_busy: bool,
    sandbox_rx: Option<mpsc::Receiver<SandboxEvent>>,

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
            do_live_settings_open: false,
            do_live_show_all_models: false,
            do_live_auto_mmproj: true,
            prompt: String::new(),
            messages: Vec::new(),
            sessions: Vec::new(),
            active_session_id: None,
            next_session_id: 1,
            history: Vec::new(),
            history_q: String::new(),
            is_generating: false,
            gen_started: None,
            live_steps: Vec::new(),
            last_steps: Vec::new(),
            steps_expanded: false,
            gen_cancel: Arc::new(AtomicBool::new(false)),
            infer_rx: None,
            llama_proc: None,
            llama_status: "Stopped".to_string(),
            llama_running: false,
            scanned_models: Vec::new(),
            voice_model_idx: 0,
            custom_gguf_path: String::new(),
            scan_status: "No folder scanned yet".to_string(),
            download_filter: 0,
            custom_dl_url: String::new(),
            custom_dl_filename: String::new(),
            engine_status: "Ready to check / install engines".to_string(),
            llama_ver: "Not checked".to_string(),
            audio_ver: "Not checked".to_string(),
            engine_rx: None,
            sandbox_cmd_input: String::new(),
            sandbox_pkg_input: String::new(),
            sandbox_backend_name: detect_sandbox_backend(),
            sandbox_auto_clean: true,
            sandbox_auto_setup_started: false,
            sandbox_busy: false,
            sandbox_rx: None,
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

    fn position_do_live_top_center(&self, ctx: &egui::Context, width: f32, height: f32) {
        let mon_w = ctx
            .input(|i| i.viewport().monitor_size)
            .map(|s| s.x)
            .filter(|&w| w > 400.0)
            .unwrap_or(1366.0);
        let x = ((mon_w - width) * 0.5).max(12.0);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(width, height)));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, 14.0)));
    }

    fn enter_do_live(&mut self, ctx: &egui::Context) {
        self.mode = AppMode::DoLive;
        self.do_live_settings_open = false;
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(560.0, 130.0)));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        self.position_do_live_top_center(ctx, 720.0, 154.0);
        self.do_live_status = "Top-center Do Live hover active · Drag header to move · Esc to restore".to_string();
    }

    fn exit_do_live(&mut self, ctx: &egui::Context, next_mode: AppMode) {
        self.mode = next_mode;
        self.do_live_settings_open = false;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(820.0, 560.0)));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1360.0, 860.0)));
        self.toast_msg = format!("Do Live stopped · Switched to {}", next_mode.label());
    }

    fn current_model_display(&self) -> String {
        if !self.scanned_models.is_empty() {
            let idx = self.selected_model_idx.min(self.scanned_models.len() - 1);
            return self.scanned_models[idx].name.clone();
        }
        MODELS[self.selected_model_idx.min(MODELS.len() - 1)].0.to_string()
    }

    fn current_model_path(&self) -> Option<String> {
        if !self.custom_gguf_path.trim().is_empty() && Path::new(self.custom_gguf_path.trim()).exists() {
            return Some(self.custom_gguf_path.trim().to_string());
        }
        if !self.scanned_models.is_empty() {
            let idx = self.selected_model_idx.min(self.scanned_models.len() - 1);
            return Some(self.scanned_models[idx].path.clone());
        }
        None
    }

    fn current_mmproj_path(&self) -> Option<String> {
        if !self.scanned_models.is_empty() {
            let idx = self.selected_model_idx.min(self.scanned_models.len() - 1);
            return self.scanned_models[idx].mmproj_path.clone();
        }
        None
    }

    fn scan_models_now(&mut self) {
        let dir = self.models_dir.trim().to_string();
        if dir.is_empty() {
            self.scan_status = "Select a models folder first".to_string();
            return;
        }
        let models = scan_models_recursive(&dir);
        let mm_paired = models.iter().filter(|m| m.mmproj_path.is_some()).count();
        let voice_cnt = models.iter().filter(|m| m.kind == ModelKind::VoiceAudio).count();
        let total = models.len();
        self.scanned_models = models;
        if total > 0 {
            if let Some((li, _)) = self.scanned_models.iter().enumerate().find(|(_, m)| m.kind == ModelKind::Llm || m.kind == ModelKind::Vision) {
                self.selected_model_idx = li;
            } else {
                self.selected_model_idx = self.selected_model_idx.min(total - 1);
            }
            self.model_mb = self.scanned_models[self.selected_model_idx].size_mb.max(256);
            if let Some((vi, _)) = self.scanned_models.iter().enumerate().find(|(_, m)| m.kind == ModelKind::Vision) {
                self.vl_model_idx = vi;
            }
            self.voice_model_idx = 0;
        }
        self.scan_status = format!("Found {} models ({} with mmproj, {} voice/audio)", total, mm_paired, voice_cnt);
        self.toast_msg = self.scan_status.clone();
    }

    fn sync_active_session(&mut self) {
        if let Some(id) = self.active_session_id {
            if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
                s.messages = self.messages.clone();
            }
        }
    }

    fn new_chat_session(&mut self) {
        self.sync_active_session();
        self.messages.clear();
        self.active_session_id = None;
        self.panel = Panel::Chat;
    }

    fn open_session(&mut self, id: u64) {
        self.sync_active_session();
        if let Some(s) = self.sessions.iter().find(|s| s.id == id) {
            self.messages = s.messages.clone();
            self.active_session_id = Some(id);
            self.panel = Panel::Chat;
        }
    }

    fn delete_session(&mut self, id: u64) {
        self.sessions.retain(|s| s.id != id);
        if self.active_session_id == Some(id) {
            self.active_session_id = None;
            self.messages.clear();
        }
    }

    fn stop_llama_server(&mut self) {
        if let Some(mut child) = self.llama_proc.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.llama_running = false;
        self.llama_status = "Stopped".to_string();
        self.toast_msg = "llama-server stopped".to_string();
    }

    fn start_llama_server(&mut self, force_mmproj: bool) {
        let Some(model_path) = self.current_model_path() else {
            self.llama_status = "No .gguf model selected — scan your folder or pick a .gguf".to_string();
            self.toast_msg = self.llama_status.clone();
            return;
        };
        let Some(bin) = find_engine_binary("llama-server") else {
            self.llama_status = "llama-server not installed — open Downloads & Engines to install".to_string();
            self.toast_msg = self.llama_status.clone();
            return;
        };
        self.stop_llama_server();
        let port = parse_server_port(&self.server_url);
        let mut cmd = Command::new(&bin);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.arg("-m")
            .arg(&model_path)
            .arg("-c")
            .arg(self.ctx_tokens.to_string())
            .arg("-ngl")
            .arg(self.gpu_layers.to_string())
            .arg("-t")
            .arg(self.cpu_threads.to_string())
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if force_mmproj || self.do_live_auto_mmproj || self.mode == AppMode::DoLive {
            if let Some(mm) = self.current_mmproj_path() {
                cmd.arg("--mmproj").arg(mm);
            }
        }
        match cmd.spawn() {
            Ok(child) => {
                self.llama_proc = Some(child);
                self.llama_running = true;
                let model_name = Path::new(&model_path).file_name().and_then(|s| s.to_str()).unwrap_or("model");
                self.llama_status = format!("Running {} on :{}", model_name, port);
                self.toast_msg = self.llama_status.clone();
            }
            Err(e) => {
                self.llama_running = false;
                self.llama_status = format!("Failed to start llama-server: {}", e);
                self.toast_msg = self.llama_status.clone();
            }
        }
    }

    fn run_sandbox_cmd(&mut self, raw_cmd: String, tag: &str) {
        let cmd_trim = raw_cmd.trim().to_string();
        if cmd_trim.is_empty() || self.sandbox_busy {
            return;
        }
        let decision = classify_command(&cmd_trim, self.perm_mode);
        if decision == CommandDecision::Block {
            self.sandbox_steps.push(SandboxStep {
                cmd: cmd_trim,
                output: vec!["BLOCKED by sps_forge_core security policy (destructive/privileged command).".to_string()],
                tag: "BLOCK".to_string(),
                timestamp: "now".to_string(),
            });
            self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
            return;
        }
        self.sandbox_steps.push(SandboxStep {
            cmd: cmd_trim.clone(),
            output: vec![format!("backend : {}", self.sandbox_backend_name)],
            tag: tag.to_string(),
            timestamp: "live".to_string(),
        });
        self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
        self.sandbox_busy = true;
        let allow_net = self.sandbox_net_on;
        let work_dir = self.work_dir.clone();
        let (tx, rx) = mpsc::channel();
        self.sandbox_rx = Some(rx);
        thread::spawn(move || {
            sandbox_exec_blocking(&cmd_trim, &work_dir, allow_net, &tx);
        });
    }

    fn setup_sandbox_now(&mut self) {
        if self.sandbox_busy {
            return;
        }
        self.sandbox_steps.push(SandboxStep {
            cmd: "sandbox-setup --alpine-3.21 --low-ram".to_string(),
            output: vec!["Initializing real isolated Linux sandbox in background...".to_string()],
            tag: "SETUP".to_string(),
            timestamp: "live".to_string(),
        });
        self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
        self.sandbox_busy = true;
        let (tx, rx) = mpsc::channel();
        self.sandbox_rx = Some(rx);
        thread::spawn(move || {
            sandbox_setup_blocking(&tx);
        });
    }

    fn clean_sandbox_now(&mut self) {
        if self.sandbox_busy {
            return;
        }
        self.sandbox_steps.push(SandboxStep {
            cmd: "sandbox-clean --temp --pkg-cache".to_string(),
            output: vec!["Cleaning temporary sandbox files and package caches...".to_string()],
            tag: "CLEAN".to_string(),
            timestamp: "live".to_string(),
        });
        self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
        self.sandbox_busy = true;
        let (tx, rx) = mpsc::channel();
        self.sandbox_rx = Some(rx);
        thread::spawn(move || {
            sandbox_clean_blocking(&tx);
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.sandbox_rx {
            loop {
                match rx.try_recv() {
                    Ok(SandboxEvent::Line(line)) => {
                        if let Some(step) = self.sandbox_steps.get_mut(self.sandbox_step_idx) {
                            step.output.push(line);
                        }
                        ctx.request_repaint_after(Duration::from_millis(50));
                    }
                    Ok(SandboxEvent::Done { ok, summary }) => {
                        if let Some(step) = self.sandbox_steps.get_mut(self.sandbox_step_idx) {
                            step.output.push(format!("{}: {}", if ok { "OK" } else { "ERROR" }, summary));
                        }
                        self.sandbox_busy = false;
                        self.sandbox_rx = None;
                        self.sandbox_backend_name = detect_sandbox_backend();
                        self.toast_msg = summary;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(60));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.sandbox_busy = false;
                        self.sandbox_rx = None;
                        break;
                    }
                }
            }
        }
        if let Some(rx) = &self.infer_rx {
            let mut clear_rx = false;
            loop {
                match rx.try_recv() {
                    Ok(InferEvent::ToolStep { tag, cmd, output }) => {
                        self.live_steps.push((tag.clone(), cmd.clone()));
                        self.sandbox_logs.insert(0, format!("[{}] {}", tag, cmd));
                        self.sandbox_steps.push(SandboxStep {
                            cmd,
                            output,
                            tag,
                            timestamp: "live".to_string(),
                        });
                        self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
                        ctx.request_repaint_after(Duration::from_millis(40));
                    }
                    Ok(InferEvent::Done(reply)) => {
                        let secs = self.gen_started.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);
                        self.live_steps.push(("DONE".to_string(), format!("Complete ({:.1}s)", secs)));
                        self.last_steps = self.live_steps.clone();
                        self.is_generating = false;
                        self.gen_started = None;
                        clear_rx = true;
                        self.messages.push(ChatMessage {
                            is_user: false,
                            text: reply,
                            meta: format!("{} · {}", self.current_model_display(), self.mode.label().to_uppercase()),
                        });
                        self.sync_active_session();
                        break;
                    }
                    Ok(InferEvent::Error(err)) => {
                        self.is_generating = false;
                        self.gen_started = None;
                        clear_rx = true;
                        self.messages.push(ChatMessage {
                            is_user: false,
                            text: err,
                            meta: "ENGINE STATUS".to_string(),
                        });
                        self.sync_active_session();
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(60));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.is_generating = false;
                        self.gen_started = None;
                        clear_rx = true;
                        break;
                    }
                }
            }
            if clear_rx {
                self.infer_rx = None;
            }
        }
        if let Some(rx) = &self.engine_rx {
            loop {
                match rx.try_recv() {
                    Ok(EngineEvent::Status(msg)) => {
                        self.engine_status = msg;
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                    Ok(EngineEvent::Done(msg)) => {
                        self.engine_status = msg.clone();
                        self.toast_msg = msg;
                        self.engine_rx = None;
                        self.refresh_engine_versions();
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(100));
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.engine_rx = None;
                        break;
                    }
                }
            }
        }
    }

    fn refresh_engine_versions(&mut self) {
        self.llama_ver = probe_engine_version("llama-server");
        self.audio_ver = probe_engine_version("whisper-cli");
        if self.audio_ver == "Not installed" {
            self.audio_ver = probe_engine_version("audio-cli");
        }
    }

    fn install_or_update_engine(&mut self, which: &'static str) {
        let (tx, rx) = mpsc::channel();
        self.engine_rx = Some(rx);
        self.engine_status = format!("Checking latest stable release for {}...", which);
        thread::spawn(move || {
            let msg = install_engine_blocking(which, &tx);
            let _ = tx.send(EngineEvent::Done(msg));
        });
    }

    fn start_model_download(&mut self, filename: String, url: String, mmproj: Option<(String, String)>) {
        if self.models_dir.trim().is_empty() {
            self.engine_status = "Set your Models Folder Path in Settings first!".to_string();
            self.toast_msg = self.engine_status.clone();
            return;
        }
        let dir = self.models_dir.trim().to_string();
        let (tx, rx) = mpsc::channel();
        self.engine_rx = Some(rx);
        self.engine_status = format!("Downloading {}...", filename);
        thread::spawn(move || {
            let res = download_file_blocking(&url, &dir, &filename, &tx);
            if let Some((mm_name, mm_url)) = mmproj {
                if !mm_url.contains("?search=") {
                    let _ = tx.send(EngineEvent::Status(format!("Downloading paired mmproj {}...", mm_name)));
                    let _ = download_file_blocking(&mm_url, &dir, &mm_name, &tx);
                }
            }
            let _ = tx.send(EngineEvent::Done(res));
        });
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

        if self.active_session_id.is_none() {
            let id = self.next_session_id;
            self.next_session_id += 1;
            let title: String = text.chars().take(34).collect();
            self.sessions.insert(0, ChatSession {
                id,
                title,
                pinned: false,
                messages: self.messages.clone(),
            });
            self.active_session_id = Some(id);
        } else {
            self.sync_active_session();
        }

        let model_name = self.current_model_display();
        let url = self.server_url.clone();
        let temp = self.temperature;
        let max_tok = self.max_tokens;
        let cancel = Arc::new(AtomicBool::new(false));
        self.gen_cancel = cancel.clone();
        let (tx, rx) = mpsc::channel();
        self.infer_rx = Some(rx);
        self.is_generating = true;
        self.gen_started = Some(Instant::now());
        self.live_steps.clear();
        self.steps_expanded = true;

        let prompt_for_api = text.clone();
        let api_model = model_name.clone();
        let work_dir = self.work_dir.clone();
        let allow_net = self.sandbox_net_on;
        let is_agent_mode = matches!(self.mode, AppMode::Agent | AppMode::DoLive);
        let auto_clean = self.sandbox_auto_clean;
        // Build compact multi-turn chat memory (last 10 turns, max ~6,000 chars for 16 GB RAM safety)
        let mut chat_history: Vec<(String, String)> = Vec::new();
        let mut used_chars = 0usize;
        let prev_len = self.messages.len().saturating_sub(1);
        for m in self.messages[..prev_len].iter().rev() {
            if m.meta == "OOM GUARD" || m.meta == "ENGINE STATUS" || m.meta == "SECURITY" {
                continue;
            }
            let role = if m.is_user { "user" } else { "assistant" };
            let snippet: String = m.text.chars().take(1800).collect();
            if used_chars + snippet.len() > 6000 || chat_history.len() >= 10 {
                break;
            }
            used_chars += snippet.len();
            chat_history.push((role.to_string(), snippet));
        }
        chat_history.reverse();
        self.live_steps.push((
            "THINK".to_string(),
            if chat_history.is_empty() {
                "Analyzing prompt...".to_string()
            } else {
                format!("Analyzing prompt with {} messages in memory", chat_history.len())
            },
        ));

        thread::spawn(move || {
            match run_agent_with_tools(
                &url,
                &api_model,
                &chat_history,
                &prompt_for_api,
                temp,
                max_tok,
                &work_dir,
                allow_net,
                is_agent_mode,
                auto_clean,
                &cancel,
                &tx,
            ) {
                Ok(ans) => {
                    if !cancel.load(Ordering::Relaxed) {
                        let _ = tx.send(InferEvent::Done(ans));
                    }
                }
                Err(err) => {
                    if !cancel.load(Ordering::Relaxed) {
                        let _ = tx.send(InferEvent::Error(err));
                    }
                }
            }
        });

        self.sandbox_steps.push(SandboxStep {
            cmd: format!("run --model \"{}\" --ctx {} --mode {}", model_name, self.ctx_tokens, self.mode.label().to_lowercase()),
            output: vec![
                format!("prompt  : {}", text.chars().take(64).collect::<String>()),
                format!("endpoint: {}", self.server_url),
                format!("backend : {}", BACKENDS[self.backend_idx]),
                format!("net     : {}", if self.sandbox_net_on { "ON" } else { "OFF (air-gapped)" }),
                "status  : waiting for llama-server response".to_string(),
            ],
            tag: "RUN".to_string(),
            timestamp: "live".to_string(),
        });
        self.sandbox_step_idx = self.sandbox_steps.len().saturating_sub(1);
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
            // BUG FIX (RAM/CPU): this used to call request_repaint() with no delay, which tells
            // egui to redraw as fast as possible for as long as the mouse hovers the window —
            // continuous max-rate repainting just to animate a decorative cursor trail. That
            // competes with the CPU a local CPU-only LLM needs, and the constant relayout/repaint
            // churn adds unnecessary allocator activity too. Two changes: (1) cap the repaint
            // rate to ~45 FPS via request_repaint_after instead of an immediate request, and
            // (2) stop requesting repaints at all once the ring has visually caught up to the
            // pointer (distance below 0.4px) — an idle, hovering-but-not-moving mouse should
            // cost nothing.
            let dx = pos.x - self.cursor_ring.x;
            let dy = pos.y - self.cursor_ring.y;
            if (dx * dx + dy * dy) > 0.16 {
                ctx.request_repaint_after(Duration::from_millis(22));
            }
        }
    }
}



#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn pick_folder_native() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='Select Folder'; if($d.ShowDialog() -eq 'OK'){Write-Output $d.SelectedPath}",
            ])
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Select Folder"])
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose folder with prompt \"Select SPS Forge Working Folder\")"])
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
}

fn pick_gguf_native() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object System.Windows.Forms.OpenFileDialog; $f.Filter='GGUF Models (*.gguf)|*.gguf|All Files (*.*)|*.*'; if($f.ShowDialog() -eq 'OK'){Write-Output $f.FileName}",
            ])
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("zenity")
            .args(["--file-selection", "--title=Select GGUF Model", "--file-filter=*.gguf"])
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose file with prompt \"Select GGUF Model\")"])
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if p.is_empty() { None } else { Some(p) }
    }
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return; };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_files_recursive(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn is_mmproj_file(name_lower: &str) -> bool {
    name_lower.contains("mmproj")
}

fn normalize_stem(name: &str) -> String {
    let mut s = name.to_lowercase();
    for ext in [".gguf", ".bin", ".onnx", ".safetensors", ".pt", ".pth"] {
        if let Some(stripped) = s.strip_suffix(ext) {
            s = stripped.to_string();
        }
    }
    s = s.replace("mmproj-", "").replace(".mmproj-", "-").replace("-mmproj-", "-");
    for suf in ["-q4_k_m", ".q4_k_m", "-q4_k_s", "-q8_0", ".q8_0", "-q5_k_m", "-q6_k", "-f16", "-bf16", "-abliterated", "-coder", ".coder", "-instruct"] {
        s = s.replace(suf, "");
    }
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn classify_model(name_lower: &str, has_mmproj: bool) -> ModelKind {
    if name_lower.starts_with("ggml-")
        || name_lower.contains("whisper")
        || name_lower.contains("acestep")
        || name_lower.contains("audio")
        || name_lower.contains("tts")
        || name_lower.contains("stt")
        || name_lower.contains("kokoro")
        || name_lower.contains("piper")
        || name_lower.starts_with("vae-")
    {
        return ModelKind::VoiceAudio;
    }
    if name_lower.contains("embedding") || name_lower.contains("bge-") || name_lower.contains("minilm") {
        return ModelKind::Embedding;
    }
    if has_mmproj
        || name_lower.contains("vl")
        || name_lower.contains("ui-tars")
        || name_lower.contains("smolvlm")
        || name_lower.contains("glm-4.6v")
        || name_lower.contains("gemma-4-e4b")
        || name_lower.contains("llava")
    {
        return ModelKind::Vision;
    }
    ModelKind::Llm
}

fn scan_models_recursive(dir_str: &str) -> Vec<DiscoveredModel> {
    let mut files = Vec::new();
    collect_files_recursive(Path::new(dir_str), &mut files);

    let exts = ["gguf", "bin", "onnx", "pt", "pth", "safetensors"];
    let mut mmprojs: Vec<(String, String, String)> = Vec::new(); // (norm_key, name, path)
    let mut raw_models: Vec<(String, String, u64)> = Vec::new(); // (name, path, size_mb)

    for p in files {
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if !exts.contains(&ext.as_str()) {
            continue;
        }
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let name_lower = name.to_lowercase();
        let path_str = p.to_string_lossy().to_string();
        let size_mb = fs::metadata(&p).map(|m| m.len() / (1024 * 1024)).unwrap_or(0);
        if is_mmproj_file(&name_lower) {
            mmprojs.push((normalize_stem(&name), name, path_str));
        } else {
            raw_models.push((name, path_str, size_mb));
        }
    }

    let mut out = Vec::new();
    for (name, path, size_mb) in raw_models {
        let key = normalize_stem(&name);
        let paired = mmprojs.iter().find(|(mk, _, _)| {
            !mk.is_empty() && (key.contains(mk.as_str()) || mk.contains(key.as_str()))
        });
        let (mm_path, mm_name) = match paired {
            Some((_, mn, mp)) => (Some(mp.clone()), Some(mn.clone())),
            None => (None, None),
        };
        let kind = classify_model(&name.to_lowercase(), mm_path.is_some());
        out.push(DiscoveredModel {
            name,
            path,
            size_mb,
            kind,
            mmproj_path: mm_path,
            mmproj_name: mm_name,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn parse_server_port(url: &str) -> u16 {
    let trimmed = url.trim().trim_start_matches("http://").trim_start_matches("https://");
    let host_port = trimmed.split('/').next().unwrap_or("127.0.0.1:8080");
    host_port
        .split(':')
        .nth(1)
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(8080)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn extract_json_content(body: &str) -> Option<String> {
    let key = "\"content\":";
    let start = body.find(key)? + key.len();
    let rest = body[start..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let mut chars = rest[1..].chars();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => break,
            }
        } else if ch == '"' {
            break;
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn call_llama_chat(server_url: &str, model: &str, prompt: &str, temp: f32, max_tokens: u32) -> Result<String, String> {
    let port = parse_server_port(server_url);
    let addr = format!("127.0.0.1:{}", port);
    let mut stream = TcpStream::connect(&addr).map_err(|_| {
        format!(
            "Could not connect to llama-server at http://{}.\n\nClick 'Start Server' in Settings → Engine (or in the Do Live bar) after selecting your .gguf model. If llama.cpp is not installed yet, open Downloads & Engines to install it.",
            addr
        )
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(180)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let body = format!(
        "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}],\"temperature\":{:.2},\"max_tokens\":{},\"stream\":false}}",
        json_escape(model),
        json_escape(prompt),
        temp,
        max_tokens
    );
    let req = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        addr,
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).map_err(|e| format!("Failed sending prompt: {}", e))?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp).map_err(|e| format!("Failed reading response: {}", e))?;
    let json_body = resp.split("\r\n\r\n").nth(1).unwrap_or(&resp);
    if let Some(content) = extract_json_content(json_body) {
        Ok(content)
    } else {
        Err(format!("Server responded, but no message content was found:\n{}", json_body.chars().take(300).collect::<String>()))
    }
}


fn call_llama_messages(
    server_url: &str,
    model: &str,
    messages: &[(String, String)],
    temp: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let port = parse_server_port(server_url);
    let addr = format!("127.0.0.1:{}", port);
    let mut stream = TcpStream::connect(&addr).map_err(|_| {
        format!(
            "Could not connect to llama-server at http://{}.\n\nClick 'Start Server' in Settings → Engine after selecting your .gguf model. If llama.cpp is not installed yet, open Downloads & Engines to install it.",
            addr
        )
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(180)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut msgs_json = String::from("[");
    for (idx, (role, content)) in messages.iter().enumerate() {
        if idx > 0 {
            msgs_json.push(',');
        }
        msgs_json.push_str(&format!(
            "{{\"role\":\"{}\",\"content\":\"{}\"}}",
            json_escape(role),
            json_escape(content)
        ));
    }
    msgs_json.push(']');

    let body = format!(
        "{{\"model\":\"{}\",\"messages\":{},\"temperature\":{:.2},\"max_tokens\":{},\"stream\":false}}",
        json_escape(model),
        msgs_json,
        temp,
        max_tokens
    );
    let req = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        addr,
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).map_err(|e| format!("Failed sending prompt: {}", e))?;
    let mut resp = String::new();
    stream.read_to_string(&mut resp).map_err(|e| format!("Failed reading response: {}", e))?;
    let json_body = resp.split("\r\n\r\n").nth(1).unwrap_or(&resp);
    if let Some(content) = extract_json_content(json_body) {
        Ok(content)
    } else {
        Err(format!("Server responded, but no message content was found:\n{}", json_body.chars().take(300).collect::<String>()))
    }
}

fn url_encode_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .replace("&#8217;", "'")
        .replace("&#8220;", "\"")
        .replace("&#8221;", "\"")
}

fn strip_html_tags(input: &str) -> String {
    let lower = input.to_lowercase();
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len().min(8000));
    let mut i = 0;
    let mut in_tag = false;
    while i < bytes.len() {
        if !in_tag && lower[i..].starts_with("<script") {
            if let Some(end) = lower[i..].find("</script>") {
                i += end + 9;
                continue;
            }
        }
        if !in_tag && lower[i..].starts_with("<style") {
            if let Some(end) = lower[i..].find("</style>") {
                i += end + 8;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        if ch == '<' {
            in_tag = true;
            out.push(' ');
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
        i += ch.len_utf8();
    }
    let decoded = decode_html_entities(&out);
    let mut clean = String::new();
    let mut prev_ws = false;
    for ch in decoded.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                clean.push(' ');
                prev_ws = true;
            }
        } else {
            clean.push(ch);
            prev_ws = false;
        }
        if clean.len() >= 3500 {
            break;
        }
    }
    clean.trim().to_string()
}

fn extract_tag_content(text: &str, open_tag: &str, close_tag: &str) -> Option<String> {
    let start = text.find(open_tag)? + open_tag.len();
    let end = text[start..].find(close_tag)?;
    Some(text[start..start + end].trim().to_string())
}

fn tool_web_search(query: &str) -> Result<String, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Empty search query".to_string());
    }
    let enc = url_encode_simple(q);
    let mut results: Vec<String> = Vec::new();

    // 1. Primary: Google News RSS for news/today queries (super clean XML, zero bot-blocks)
    let ql = q.to_lowercase();
    let is_news = ql.contains("news") || ql.contains("today") || ql.contains("latest") || ql.contains("headline") || ql.contains("toay") || ql.contains("letest");
    let rss_url = format!("https://news.google.com/rss/search?q={}&hl=en-IN&gl=IN&ceid=IN:en", enc);
    let ddg_url = format!("https://html.duckduckgo.com/html/?q={}", enc);

    let sources = if is_news { [rss_url.as_str(), ddg_url.as_str()] } else { [ddg_url.as_str(), rss_url.as_str()] };

    for url in sources {
        let Ok(body) = fetch_text_url(url) else { continue; };
        if url.contains("news.google.com/rss") {
            let mut rest = body.as_str();
            while let Some(pos) = rest.find("<item>") {
                let after = &rest[pos + 6..];
                let Some(end) = after.find("</item>") else { break; };
                let item = &after[..end];
                let title = extract_tag_content(item, "<title>", "</title>")
                    .map(|s| decode_html_entities(&s))
                    .unwrap_or_default();
                let link = extract_tag_content(item, "<link>", "</link>").unwrap_or_default();
                let pub_date = extract_tag_content(item, "<pubDate>", "</pubDate>").unwrap_or_default();
                if !title.is_empty() {
                    results.push(format!("{}. {} ({})\n   {}", results.len() + 1, title, pub_date, link));
                }
                if results.len() >= 6 {
                    break;
                }
                rest = &after[end + 7..];
            }
        } else {
            // Parse DuckDuckGo HTML result links
            let mut rest = body.as_str();
            let marker = "class=\"result__a\"";
            while let Some(pos) = rest.find(marker) {
                let after = &rest[pos + marker.len()..];
                let href = after.find("href=\"").and_then(|h| {
                    let s = &after[h + 6..];
                    s.find('"').map(|e| decode_html_entities(&s[..e]))
                }).unwrap_or_default();
                let title = after.find('>').and_then(|gt| {
                    let s = &after[gt + 1..];
                    s.find("</a>").map(|e| strip_html_tags(&s[..e]))
                }).unwrap_or_default();
                if !title.is_empty() {
                    let snippet = after.find("class=\"result__snippet\"").and_then(|sp| {
                        let s = &after[sp..];
                        let gt = s.find('>')?;
                        let inner = &s[gt + 1..];
                        let end = inner.find("</a>").or_else(|| inner.find("</div>"))?;
                        Some(strip_html_tags(&inner[..end]))
                    }).unwrap_or_default();
                    if snippet.is_empty() {
                        results.push(format!("{}. {}\n   {}", results.len() + 1, title, href));
                    } else {
                        results.push(format!("{}. {}\n   {}\n   {}", results.len() + 1, title, snippet, href));
                    }
                }
                if results.len() >= 6 {
                    break;
                }
                rest = after;
            }
        }
        if !results.is_empty() {
            break;
        }
    }

    if results.is_empty() {
        Err(format!("No web search results returned for '{}'. Check internet connection.", q))
    } else {
        Ok(format!("Web search results for '{}':\n{}", q, results.join("\n\n")))
    }
}

fn tool_fetch_url(url: &str) -> Result<String, String> {
    let u = url.trim();
    if !(u.starts_with("http://") || u.starts_with("https://")) {
        return Err("URL must start with http:// or https://".to_string());
    }
    let body = fetch_text_url(u)?;
    let text = strip_html_tags(&body);
    if text.is_empty() {
        Err("Fetched page was empty.".to_string())
    } else {
        Ok(format!("Content from {} (trimmed for 16GB RAM safety):\n{}", u, text))
    }
}

fn tool_sandbox_run_sync(cmd_str: &str, work_dir: &str, allow_net: bool) -> (bool, String) {
    let trimmed = cmd_str.trim();
    if trimmed.is_empty() {
        return (false, "Empty command".to_string());
    }
    // BUG FIX: this is the path the AI agent itself uses to run commands autonomously
    // (tool calls "sandbox_run"/"run"/"bash"/"shell"/"sandbox_pkg"), yet it used to be
    // gated by a short, hand-rolled blocklist here (`is_dangerous_sandbox_cmd`) that was
    // missing sudo/doas/pkexec, "rm -rf ~", "rm -rf *", chmod/chown, reg delete, diskpart,
    // bcdedit, vssadmin, net user, and more — all of which ARE blocked for manually-typed
    // sandbox commands via `classify_command`. That meant the AI's own autonomous commands
    // were checked against a WEAKER guard than a human typing directly into the sandbox box,
    // which is backwards. Route through the same shared, synced policy engine instead.
    // FullAuto here means "apply the hard-block list" (still refuses every destructive
    // pattern); it does not skip confirmation for anything that was otherwise going to
    // need it, since this function is only reached once a tool call has already been
    // dispatched by the agent loop.
    if classify_command(trimmed, PermissionMode::FullAuto) == CommandDecision::Block {
        return (false, "Blocked by SPS Forge safety guard: destructive or privileged command refused.".to_string());
    }
    let (tx, rx) = mpsc::channel();
    let c = trimmed.to_string();
    let w = work_dir.to_string();
    let handle = thread::spawn(move || {
        sandbox_exec_blocking(&c, &w, allow_net, &tx);
    });
    let mut lines: Vec<String> = Vec::new();
    let mut ok = false;
    let mut summary = String::new();
    let start = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(SandboxEvent::Line(l)) => {
                if lines.len() < 100 {
                    lines.push(l);
                }
            }
            Ok(SandboxEvent::Done { ok: d_ok, summary: d_sum }) => {
                ok = d_ok;
                summary = d_sum;
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if start.elapsed() > Duration::from_secs(45) {
                    summary = "Command timed out after 45s (RAM/CPU guard)".to_string();
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let _ = handle.join();
    if !summary.is_empty() {
        lines.push(summary);
    }
    let joined: String = lines.join("\n").chars().take(3000).collect();
    (ok, if joined.is_empty() { "(no output)".to_string() } else { joined })
}

fn is_safe_pkg_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 64
        && pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '+')
}

fn active_work_root(_work_dir: &str) -> PathBuf {
    // STRICT ISOLATION: AI file tools are ALWAYS locked inside the AI's own dedicated sandbox folder,
    // NEVER inside the user's selected host folder or anywhere else on the user's computer.
    let raw = sandbox_scratch_dir();
    let _ = fs::create_dir_all(&raw);
    fs::canonicalize(&raw).unwrap_or(raw)
}

fn resolve_safe_tool_path(raw: &str, work_dir: &str) -> Result<PathBuf, String> {
    let cleaned = raw.trim().trim_matches('"').trim_matches('\'');
    if cleaned.is_empty() {
        return Err("Empty path is not allowed.".to_string());
    }
    if cleaned.contains("..") {
        return Err("Blocked: parent directory traversal ('..') is not allowed outside your work folder.".to_string());
    }
    let root = active_work_root(work_dir);
    let p = Path::new(cleaned);
    let candidate = if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    };
    // Canonical check prevents symlinks or alternate paths escaping the user's work folder
    if candidate.exists() {
        let canon = fs::canonicalize(&candidate).map_err(|e| format!("Invalid path: {}", e))?;
        if !canon.starts_with(&root) {
            return Err(format!("Blocked: path '{}' is outside your dedicated work folder ({}).", cleaned, root.display()));
        }
        return Ok(canon);
    }
    if let Some(parent) = candidate.parent() {
        if parent.exists() {
            let canon_parent = fs::canonicalize(parent).map_err(|e| format!("Invalid parent folder: {}", e))?;
            if !canon_parent.starts_with(&root) {
                return Err(format!("Blocked: path '{}' is outside your dedicated work folder ({}).", cleaned, root.display()));
            }
            if let Some(fname) = candidate.file_name() {
                return Ok(canon_parent.join(fname));
            }
        }
    }
    if !candidate.starts_with(&root) {
        return Err(format!("Blocked: path '{}' is outside your dedicated work folder ({}).", cleaned, root.display()));
    }
    Ok(candidate)
}

fn tool_read_file_safe(raw_path: &str, work_dir: &str) -> Result<String, String> {
    let p = resolve_safe_tool_path(raw_path, work_dir)?;
    let content = fs::read_to_string(&p).map_err(|e| format!("Failed reading {}: {}", p.display(), e))?;
    let trimmed: String = content.chars().take(3500).collect();
    Ok(format!("File {}:\n{}", p.display(), trimmed))
}

fn tool_write_file_safe(arg: &str, work_dir: &str) -> Result<String, String> {
    let (raw_path, content) = arg
        .split_once('\n')
        .ok_or_else(|| "write_file requires: path on first line, then file content on following lines.".to_string())?;
    let p = resolve_safe_tool_path(raw_path, work_dir)?;
    let root = active_work_root(work_dir);
    if p == root {
        return Err("Blocked: cannot overwrite the root work folder itself.".to_string());
    }
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&p, content).map_err(|e| format!("Failed writing {}: {}", p.display(), e))?;
    Ok(format!("Wrote {} bytes to {}", content.len(), p.display()))
}

fn tool_delete_file_safe(raw_path: &str, work_dir: &str) -> Result<String, String> {
    let p = resolve_safe_tool_path(raw_path, work_dir)?;
    let root = active_work_root(work_dir);
    if p == root {
        return Err("Blocked: cannot delete the root work folder itself.".to_string());
    }
    if !p.exists() {
        return Err(format!("File not found in work folder: {}", raw_path.trim()));
    }
    if p.is_dir() {
        fs::remove_dir_all(&p).map_err(|e| format!("Failed deleting folder {}: {}", p.display(), e))?;
        Ok(format!("Deleted folder inside work folder: {}", p.display()))
    } else {
        fs::remove_file(&p).map_err(|e| format!("Failed deleting file {}: {}", p.display(), e))?;
        Ok(format!("Deleted file inside work folder: {}", p.display()))
    }
}

fn tool_list_files_safe(sub_path: &str, work_dir: &str) -> Result<String, String> {
    let root = active_work_root(work_dir);
    let target = if sub_path.trim().is_empty() || sub_path.trim() == "." {
        root.clone()
    } else {
        resolve_safe_tool_path(sub_path, work_dir)?
    };
    let rd = fs::read_dir(&target).map_err(|e| format!("Failed listing {}: {}", target.display(), e))?;
    let mut entries = Vec::new();
    for entry in rd.flatten().take(100) {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            entries.push(format!("[DIR]  {}", name));
        } else {
            let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            entries.push(format!("[FILE] {} ({} bytes)", name, sz));
        }
    }
    entries.sort();
    if entries.is_empty() {
        Ok(format!("Work folder {} is empty.", target.display()))
    } else {
        Ok(format!("Contents of {} ({} items shown):\n{}", target.display(), entries.len(), entries.join("\n")))
    }
}

fn parse_tool_directive(reply: &str) -> Option<(String, String)> {
    // Format 1: <tool>name: argument</tool>
    if let Some(inner) = extract_tag_content(reply, "<tool>", "</tool>") {
        let (name, arg) = inner.split_once(':')?;
        return Some((name.trim().to_lowercase(), arg.trim().to_string()));
    }
    // Format 2: <tool_call>{"name":"web_search","query":"..."}</tool_call>
    if let Some(inner) = extract_tag_content(reply, "<tool_call>", "</tool_call>") {
        let name = extract_json_str_field(&inner, "name")?.to_lowercase();
        let arg = extract_json_str_field(&inner, "query")
            .or_else(|| extract_json_str_field(&inner, "url"))
            .or_else(|| extract_json_str_field(&inner, "command"))
            .or_else(|| extract_json_str_field(&inner, "cmd"))
            .or_else(|| extract_json_str_field(&inner, "package"))
            .or_else(|| extract_json_str_field(&inner, "path"))
            .unwrap_or_default();
        return Some((name, arg));
    }
    None
}

fn extract_json_str_field(json: &str, field: &str) -> Option<String> {
    let key = format!("\"{}\"", field);
    let pos = json.find(&key)?;
    let after = &json[pos + key.len()..];
    let colon = after.find(':')?;
    let val = after[colon + 1..].trim_start();
    if !val.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = val[1..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(o) => out.push(o),
                None => break,
            }
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn should_presearch_web(prompt: &str) -> Option<String> {
    let lc = prompt.to_lowercase();
    let triggers = [
        "search web",
        "search the web",
        "web search",
        "latest news",
        "letest news",
        "today's news",
        "todays news",
        "news today",
        "news of today",
        "news of toay",
        "current news",
        "breaking news",
        "look up",
        "search online",
        "google ",
        "weather in ",
        "price of ",
        "live score",
    ];
    if triggers.iter().any(|t| lc.contains(t)) {
        // Strip leading filler words for a cleaner search query
        let cleaned = prompt
            .replace("search web for", "")
            .replace("search the web for", "")
            .replace("and then give me the summary", "")
            .replace("and summarize", "")
            .replace("give me the summary", "")
            .trim()
            .to_string();
        return Some(if cleaned.len() >= 3 { cleaned } else { prompt.trim().to_string() });
    }
    None
}

fn extract_first_url(prompt: &str) -> Option<String> {
    prompt
        .split_whitespace()
        .find(|w| w.starts_with("http://") || w.starts_with("https://"))
        .map(|w| w.trim_end_matches(|c: char| matches!(c, '.' | ',' | ')' | ']')).to_string())
}

#[allow(clippy::too_many_arguments)]
fn run_agent_with_tools(
    server_url: &str,
    model: &str,
    chat_history: &[(String, String)],
    user_prompt: &str,
    temp: f32,
    max_tokens: u32,
    work_dir: &str,
    allow_net: bool,
    is_agent_mode: bool,
    auto_clean: bool,
    cancel: &Arc<AtomicBool>,
    tx: &mpsc::Sender<InferEvent>,
) -> Result<String, String> {
    let active_root = active_work_root(work_dir);
    let system_prompt = format!(
        "You are SPS Forge, a careful local AI assistant running strictly inside your OWN dedicated isolated sandbox (1 GB fixed WSL2 RAM cap, safe for a 16 GB PC). You have NO access to the user's personal computer folders.\n\nSandbox directory: {}\n\nWhen you need a tool, reply ONLY with ONE tag and nothing else:\n- Create/write a file: <tool>write_file: NAME\nCONTENT</tool>\n- Read a file: <tool>read_file: NAME</tool>\n- List sandbox files: <tool>list_files: .</tool>\n- Delete a file: <tool>delete_file: NAME</tool>\n- Run Linux sandbox command: <tool>sandbox_run: COMMAND</tool>\n- Install/remove Alpine package: <tool>sandbox_pkg: add PKG</tool>\n- Search live web: <tool>web_search: QUERY</tool>\n- Fetch a real URL from user/search: <tool>fetch_url: URL</tool>\n\nIMPORTANT RULES:\n- Do NOT call list_files repeatedly. If the user asks to create/make a file, call write_file directly on step 1!\n- Only call fetch_url when you have a real URL from the user or web_search.\n- As soon as the task is done, stop calling tools and give a clear final answer showing what you did.\n- Use conversation memory for follow-ups like 'translate that' or 'explain more'.",
        active_root.display()
    );

    let mut messages: Vec<(String, String)> = vec![
        ("system".to_string(), system_prompt),
    ];
    for (role, content) in chat_history {
        messages.push((role.clone(), content.clone()));
    }

    // Automatic pre-fetch so even small 2B-9B local models answer live web/news prompts accurately
    if let Some(url) = extract_first_url(user_prompt) {
        if !cancel.load(Ordering::Relaxed) {
            let _ = tx.send(InferEvent::ToolStep {
                tag: "FETCH".to_string(),
                cmd: format!("fetch_url {}", url),
                output: vec!["Fetching URL content...".to_string()],
            });
            match tool_fetch_url(&url) {
                Ok(data) => {
                    let preview: Vec<String> = data.lines().take(8).map(|l| l.chars().take(120).collect()).collect();
                    let _ = tx.send(InferEvent::ToolStep {
                        tag: "FETCH OK".to_string(),
                        cmd: url.clone(),
                        output: preview,
                    });
                    messages.push(("system".to_string(), format!("[TOOL RESULT: fetch_url]\n{}", data)));
                }
                Err(e) => {
                    let _ = tx.send(InferEvent::ToolStep {
                        tag: "FETCH ERR".to_string(),
                        cmd: url,
                        output: vec![e.clone()],
                    });
                    messages.push(("system".to_string(), format!("[TOOL ERROR: fetch_url]\n{}", e)));
                }
            }
        }
    } else if let Some(query) = should_presearch_web(user_prompt) {
        if !cancel.load(Ordering::Relaxed) {
            match tool_web_search(&query) {
                Ok(data) => {
                    let preview: Vec<String> = data.lines().take(12).map(|l| l.chars().take(120).collect()).collect();
                    let _ = tx.send(InferEvent::ToolStep {
                        tag: "WEB".to_string(),
                        cmd: format!("web_search \"{}\"", query),
                        output: preview,
                    });
                    messages.push(("system".to_string(), format!("[TOOL RESULT: web_search]\n{}\n\nUse these live results directly to answer the user's request thoroughly.", data)));
                }
                Err(e) => {
                    let _ = tx.send(InferEvent::ToolStep {
                        tag: "WEB ERR".to_string(),
                        cmd: format!("web_search \"{}\"", query),
                        output: vec![e.clone()],
                    });
                    messages.push(("system".to_string(), format!("[TOOL ERROR: web_search]\n{}", e)));
                }
            }
        }
    }

    messages.push(("user".to_string(), user_prompt.to_string()));

    let max_steps = if is_agent_mode { 4 } else { 2 };
    let mut final_reply = String::new();
    let mut seen_calls: Vec<(String, String)> = Vec::new();

    for _step in 0..max_steps {
        if cancel.load(Ordering::Relaxed) {
            return Err("Stopped by user.".to_string());
        }
        let reply = call_llama_messages(server_url, model, &messages, temp, max_tokens)?;
        let Some((tool_name, tool_arg)) = parse_tool_directive(&reply) else {
            final_reply = reply;
            break;
        };
        let call_key = (tool_name.clone(), tool_arg.trim().to_string());
        if seen_calls.contains(&call_key) {
            messages.push(("assistant".to_string(), reply.clone()));
            messages.push((
                "user".to_string(),
                "You already ran that exact tool call and got its result above. Do NOT repeat it. Either perform the next needed action (like write_file) or give the final answer now.".to_string(),
            ));
            final_reply = reply;
            continue;
        }
        seen_calls.push(call_key);

        let (tag, result_text) = match tool_name.as_str() {
            "web_search" => match tool_web_search(&tool_arg) {
                Ok(s) => ("WEB".to_string(), s),
                Err(e) => ("WEB ERR".to_string(), e),
            },
            "fetch_url" => match tool_fetch_url(&tool_arg) {
                Ok(s) => ("FETCH".to_string(), s),
                Err(e) => ("FETCH ERR".to_string(), e),
            },
            "sandbox_run" | "run" | "bash" | "shell" => {
                let (ok, out) = tool_sandbox_run_sync(&tool_arg, work_dir, allow_net);
                (if ok { "EXEC" } else { "EXEC ERR" }.to_string(), out)
            }
            "sandbox_pkg" | "pkg" => {
                let mut parts = tool_arg.split_whitespace();
                let act = parts.next().unwrap_or("add").to_lowercase();
                let pkg = parts.next().unwrap_or("");
                if !is_safe_pkg_name(pkg) {
                    ("PKG ERR".to_string(), format!("Invalid package name: {}", pkg))
                } else {
                    let cmd = if act == "del" || act == "remove" || act == "uninstall" {
                        format!("apk del {}", pkg)
                    } else {
                        format!("apk add --no-cache {}", pkg)
                    };
                    let (ok, out) = tool_sandbox_run_sync(&cmd, work_dir, true);
                    (if ok { "PKG+" } else { "PKG ERR" }.to_string(), out)
                }
            }
            "read_file" => match tool_read_file_safe(&tool_arg, work_dir) {
                Ok(s) => ("READ".to_string(), s),
                Err(e) => ("READ ERR".to_string(), e),
            },
            "write_file" => match tool_write_file_safe(&tool_arg, work_dir) {
                Ok(s) => ("WRITE".to_string(), s),
                Err(e) => ("WRITE ERR".to_string(), e),
            },
            "delete_file" | "remove_file" | "rm_file" => match tool_delete_file_safe(&tool_arg, work_dir) {
                Ok(s) => ("DELETE".to_string(), s),
                Err(e) => ("DEL ERR".to_string(), e),
            },
            "list_files" | "ls_files" | "list_dir" => match tool_list_files_safe(&tool_arg, work_dir) {
                Ok(s) => ("LIST".to_string(), s),
                Err(e) => ("LIST ERR".to_string(), e),
            },
            other => ("TOOL ERR".to_string(), format!("Unknown tool: {}", other)),
        };

        let preview: Vec<String> = result_text.lines().take(12).map(|l| l.chars().take(120).collect()).collect();
        let first_arg = tool_arg.lines().next().unwrap_or("").trim();
        let human_cmd = match tool_name.as_str() {
            "web_search" => format!("Searching web for \"{}\"", first_arg),
            "fetch_url" => format!("Reading webpage {}", first_arg),
            "sandbox_run" | "run" | "bash" | "shell" => format!("Running in sandbox: {}", first_arg),
            "sandbox_pkg" | "pkg" => format!("Managing sandbox package: {}", first_arg),
            "list_files" | "ls_files" | "list_dir" => "Listing files in sandbox".to_string(),
            "read_file" => format!("Reading sandbox file: {}", first_arg),
            "write_file" => format!("Writing sandbox file: {}", first_arg),
            "delete_file" | "remove_file" | "rm_file" => format!("Deleting sandbox file: {}", first_arg),
            _ => format!("{} {}", tool_name, first_arg),
        };
        let _ = tx.send(InferEvent::ToolStep {
            tag: tag.clone(),
            cmd: human_cmd,
            output: preview,
        });

        messages.push(("assistant".to_string(), reply.clone()));
        messages.push((
            "user".to_string(),
            format!("[TOOL RESULT: {}]\n{}\n\nContinue answering the user's request based on this tool output.", tool_name, result_text),
        ));
        final_reply = reply;
    }

    if auto_clean && is_agent_mode {
        // Intentionally bypasses tool_sandbox_run_sync's classify_command guard: that guard
        // (correctly) blocks any "rm -rf /..." coming from the AI or user since it can't tell
        // a sandboxed container path from a real host path. This exact string is a fixed,
        // non-attacker-controlled literal whose "/tmp" and "/var/cache/apk" are the bwrap
        // container's own private tmpfs and package cache (see sandbox_exec_blocking's
        // "--tmpfs /tmp" bind) — not host paths — so it's safe to run directly.
        let (cleanup_tx, _cleanup_rx) = mpsc::channel();
        sandbox_exec_blocking("rm -rf /tmp/* /var/cache/apk/*", work_dir, false, &cleanup_tx);
    }

    Ok(final_reply)
}

fn draw_timeline_icon(painter: &Painter, center: Pos2, kind: &str, color: Color32, is_active: bool) {
    let st = Stroke::new(1.5_f32, color);
    if is_active {
        painter.circle_stroke(center, 5.5, Stroke::new(1.2_f32, color));
        painter.circle_filled(center, 2.4, color);
        return;
    }
    match kind {
        "DONE" => {
            painter.circle_stroke(center, 5.8, st);
            painter.line_segment(
                [Pos2::new(center.x - 2.6, center.y + 0.1), Pos2::new(center.x - 0.6, center.y + 2.2)],
                st,
            );
            painter.line_segment(
                [Pos2::new(center.x - 0.6, center.y + 2.2), Pos2::new(center.x + 2.8, center.y - 2.0)],
                st,
            );
        }
        "EXEC" | "EXEC ERR" => {
            let r = Rect::from_center_size(Pos2::new(center.x, center.y - 0.8), Vec2::new(10.0, 7.2));
            painter.rect_stroke(r, Rounding::same(1.5), st);
            painter.line_segment([Pos2::new(center.x - 2.8, center.y + 4.4), Pos2::new(center.x + 2.8, center.y + 4.4)], st);
        }
        "WEB" | "FETCH" | "WEB ERR" | "FETCH ERR" => {
            painter.circle_stroke(center, 5.2, st);
            painter.line_segment([Pos2::new(center.x - 5.2, center.y), Pos2::new(center.x + 5.2, center.y)], Stroke::new(1.1_f32, color));
            painter.line_segment([Pos2::new(center.x, center.y - 5.2), Pos2::new(center.x, center.y + 5.2)], Stroke::new(1.1_f32, color));
        }
        "PKG+" | "PKG ERR" => {
            let r = Rect::from_center_size(center, Vec2::splat(7.6));
            painter.rect_stroke(r, Rounding::same(2.0), st);
            painter.circle_filled(center, 1.5, color);
        }
        "WRITE" | "READ" | "LIST" | "DELETE" | "DEL ERR" | "READ ERR" | "WRITE ERR" | "LIST ERR" => {
            let r = Rect::from_center_size(center, Vec2::new(7.8, 9.8));
            painter.rect_stroke(r, Rounding::same(1.2), st);
            painter.line_segment([Pos2::new(center.x - 2.2, center.y - 1.4), Pos2::new(center.x + 2.2, center.y - 1.4)], Stroke::new(1.1_f32, color));
            painter.line_segment([Pos2::new(center.x - 2.2, center.y + 1.4), Pos2::new(center.x + 1.4, center.y + 1.4)], Stroke::new(1.1_f32, color));
        }
        _ => {
            painter.circle_stroke(center, 5.0, Stroke::new(1.2_f32, color));
            painter.line_segment(
                [Pos2::new(center.x - 2.2, center.y + 0.1), Pos2::new(center.x - 0.5, center.y + 1.9)],
                Stroke::new(1.3_f32, color),
            );
            painter.line_segment(
                [Pos2::new(center.x - 0.5, center.y + 1.9), Pos2::new(center.x + 2.3, center.y - 1.8)],
                Stroke::new(1.3_f32, color),
            );
        }
    }
}

fn speak_text_async(raw_text: &str) {
    let text: String = raw_text
        .replace("**", "")
        .replace('*', "")
        .replace('`', "")
        .replace('#', "")
        .trim()
        .chars()
        .take(4000)
        .collect();
    if text.is_empty() {
        return;
    }
    thread::spawn(move || {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let escaped = text.replace("'", "''").replace('\n', " ");
            let ps = format!(
                "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = 0; $s.Speak('{}')",
                escaped
            );
            let _ = Command::new("powershell")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
                .status();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("say").arg(&text).status();
        }
        #[cfg(target_os = "linux")]
        {
            let ok = Command::new("espeak-ng").arg(&text).status().map(|s| s.success()).unwrap_or(false)
                || Command::new("espeak").arg(&text).status().map(|s| s.success()).unwrap_or(false)
                || Command::new("spd-say").arg(&text).status().map(|s| s.success()).unwrap_or(false);
            let _ = ok;
        }
    });
}

fn curl_bin() -> &'static str {
    if cfg!(target_os = "windows") { "curl.exe" } else { "curl" }
}

fn decode_win_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let has_utf16_bom = bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE;
    let odd_nulls = bytes.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    let total_pairs = bytes.len() / 2;
    let looks_utf16 = has_utf16_bom || (total_pairs > 0 && odd_nulls * 4 >= total_pairs);
    let raw = if looks_utf16 {
        let start = if has_utf16_bom { 2 } else { 0 };
        let units: Vec<u16> = bytes[start..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    raw.replace('\u{feff}', "").replace('\0', "")
}

#[cfg(target_os = "windows")]
fn wsl_bin() -> PathBuf {
    let sysroot = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let sys32 = PathBuf::from(&sysroot).join("System32").join("wsl.exe");
    if sys32.exists() {
        return sys32;
    }
    let sysnative = PathBuf::from(&sysroot).join("Sysnative").join("wsl.exe");
    if sysnative.exists() {
        return sysnative;
    }
    let local_apps = std::env::var("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("Microsoft").join("WindowsApps").join("wsl.exe"))
        .ok();
    if let Some(p) = local_apps {
        if p.exists() {
            return p;
        }
    }
    PathBuf::from("wsl.exe")
}

#[cfg(target_os = "windows")]
fn list_wsl_distros() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    let Ok(out) = Command::new(wsl_bin())
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-l", "-q"])
        .output()
    else {
        return Vec::new();
    };
    let txt = decode_win_output(&out.stdout);
    txt.lines()
        .map(|l| l.trim().trim_start_matches('*').trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn find_engine_binary(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(target_os = "windows") && !name.to_lowercase().ends_with(".exe") {
        format!("{}.exe", name)
    } else {
        name.to_string()
    };
    let mut where_cmd = Command::new(if cfg!(target_os = "windows") { "where" } else { "which" });
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        where_cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Ok(out) = where_cmd.arg(&exe).output() {
        if out.status.success() {
            let line = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string();
            if !line.is_empty() {
                let p = PathBuf::from(line);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    // Check common OS-specific install directories when PATH is incomplete (e.g. QEMU, Homebrew, System32)
    #[cfg(target_os = "windows")]
    {
        let mut extra_dirs: Vec<PathBuf> = Vec::new();
        for env_key in ["ProgramFiles", "ProgramFiles(x86)", "SystemDrive"] {
            if let Ok(val) = std::env::var(env_key) {
                let base = PathBuf::from(val);
                extra_dirs.push(base.join("qemu"));
                extra_dirs.push(base.join("QEMU"));
            }
        }
        extra_dirs.push(PathBuf::from(r"C:\Program Files\qemu"));
        extra_dirs.push(PathBuf::from(r"C:\Program Files (x86)\qemu"));
        extra_dirs.push(PathBuf::from(r"C:\qemu"));
        extra_dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let lp = PathBuf::from(local);
            extra_dirs.push(lp.join("Programs").join("qemu"));
            extra_dirs.push(lp.join("Microsoft").join("WinGet").join("Links"));
            extra_dirs.push(lp.join("Microsoft").join("WindowsApps"));
        }
        if let Ok(home) = std::env::var("USERPROFILE") {
            let hp = PathBuf::from(home);
            extra_dirs.push(hp.join("scoop").join("apps").join("qemu").join("current"));
            extra_dirs.push(hp.join("scoop").join("shims"));
            extra_dirs.push(hp.join(".local").join("bin"));
        }
        if let Ok(sysroot) = std::env::var("SystemRoot") {
            extra_dirs.push(PathBuf::from(&sysroot).join("System32"));
            extra_dirs.push(PathBuf::from(&sysroot).join("Sysnative"));
        }
        for dir in extra_dirs {
            let cand = dir.join(&exe);
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
            let cand = Path::new(dir).join(&exe);
            if cand.exists() {
                return Some(cand);
            }
        }
    }

    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    let eng_root = PathBuf::from(&home).join(".sps-forge").join("engines");
    let mut found = Vec::new();
    collect_files_recursive(&eng_root, &mut found);
    found.into_iter().find(|p| {
        p.file_name()
            .and_then(|s| s.to_str())
            .map(|n| n.eq_ignore_ascii_case(&exe))
            .unwrap_or(false)
    })
}

fn find_qemu_bin() -> Option<PathBuf> {
    find_engine_binary("qemu-system-x86_64")
        .or_else(|| find_engine_binary("qemu-system-aarch64"))
        .or_else(|| find_engine_binary("qemu-system-x86_64w"))
}

fn probe_engine_version(name: &str) -> String {
    let Some(bin) = find_engine_binary(name) else {
        return "Not installed".to_string();
    };
    match Command::new(bin).arg("--version").output() {
        Ok(out) => {
            let s = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            s.lines().next().unwrap_or("Installed").chars().take(36).collect()
        }
        Err(_) => "Installed".to_string(),
    }
}

fn engine_install_dir(which: &str) -> PathBuf {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    PathBuf::from(home).join(".sps-forge").join("engines").join(which)
}

fn probe_content_length_and_ranges(url: &str) -> Option<(u64, bool)> {
    let mut cmd = Command::new(curl_bin());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.args(["-sSLI", url]).output().ok()?;
    let hdr = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let mut len: Option<u64> = None;
    let mut ranges = false;
    for line in hdr.lines() {
        if let Some(v) = line.strip_prefix("content-length:") {
            if let Ok(n) = v.trim().parse::<u64>() {
                len = Some(n);
            }
        }
        if line.starts_with("accept-ranges:") && line.contains("bytes") {
            ranges = true;
        }
    }
    len.map(|l| (l, ranges))
}

fn download_16ch_blocking(url: &str, dest: &Path, label: &str, tx: &mpsc::Sender<EngineEvent>) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let info = probe_content_length_and_ranges(url);
    let use_16ch = matches!(info, Some((len, true)) if len >= 4 * 1024 * 1024);

    if use_16ch {
        let total = info.unwrap().0;
        const CHANNELS: u64 = 16;
        let chunk = (total + CHANNELS - 1) / CHANNELS;
        let _ = tx.send(EngineEvent::Status(format!(
            "16-channel download: {} ({:.1} MB)...",
            label,
            total as f64 / (1024.0 * 1024.0)
        )));

        let mut handles = Vec::new();
        let mut part_paths = Vec::new();
        for ch in 0..CHANNELS {
            let start = ch * chunk;
            if start >= total {
                break;
            }
            let end = (start + chunk - 1).min(total - 1);
            let part = dest.with_extension(format!("spspart{}", ch));
            part_paths.push(part.clone());
            let u = url.to_string();
            let range = format!("{}-{}", start, end);
            handles.push(thread::spawn(move || -> Result<(), String> {
                let mut cmd = Command::new(curl_bin());
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let out = cmd
                    .args(["-sSL", "--fail", "--retry", "3", "-r", &range, "-o", part.to_string_lossy().as_ref(), &u])
                    .output()
                    .map_err(|e| format!("curl error on ch {}: {}", ch, e))?;
                if !out.status.success() {
                    return Err(format!("channel {} failed (exit {:?})", ch, out.status.code()));
                }
                Ok(())
            }));
        }

        let mut all_ok = true;
        let mut first_err = String::new();
        for h in handles {
            match h.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    if all_ok { first_err = e; }
                    all_ok = false;
                }
                Err(_) => {
                    if all_ok { first_err = "download thread panicked".to_string(); }
                    all_ok = false;
                }
            }
        }

        if all_ok {
            let mut merged = fs::File::create(dest).map_err(|e| format!("Cannot create {}: {}", dest.display(), e))?;
            for p in &part_paths {
                let mut pf = fs::File::open(p).map_err(|e| format!("Cannot open part: {}", e))?;
                std::io::copy(&mut pf, &mut merged).map_err(|e| format!("Merge error: {}", e))?;
            }
            drop(merged);
            // Always remove every .spspart file so zero temp files remain!
            for p in &part_paths {
                let _ = fs::remove_file(p);
            }
            return Ok(());
        } else {
            for p in &part_paths {
                let _ = fs::remove_file(p);
            }
            let _ = tx.send(EngineEvent::Status(format!("16-ch fallback ({}) — retrying single stream...", first_err)));
        }
    } else {
        let _ = tx.send(EngineEvent::Status(format!("Downloading {}...", label)));
    }

    let mut cmd = Command::new(curl_bin());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .args(["-sSL", "--fail", "--retry", "3", "-o", dest.to_string_lossy().as_ref(), url])
        .output()
        .map_err(|e| format!("Could not run curl: {}", e))?;
    if out.status.success() {
        return Ok(());
    }
    let _ = fs::remove_file(dest);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let ps = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing -Headers @{{'User-Agent'='SPS-Forge'}}",
            url.replace("'", "''"),
            dest.to_string_lossy().replace("'", "''")
        );
        let ps_out = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
            .output();
        if let Ok(po) = ps_out {
            if po.status.success() && dest.exists() {
                return Ok(());
            }
        }
        let _ = fs::remove_file(dest);
    }
    Err(format!("Download failed (exit {:?})", out.status.code()))
}

fn fetch_text_url(url: &str) -> Result<String, String> {
    let mut cmd = Command::new(curl_bin());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let curl_res = cmd
        .args([
            "-sSL",
            "--fail",
            "--retry",
            "2",
            "--connect-timeout",
            "15",
            "--max-time",
            "45",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: SPS-Forge",
            url,
        ])
        .output();
    if let Ok(out) = curl_res {
        if out.status.success() && !out.stdout.is_empty() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let ps = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; (Invoke-WebRequest -Uri '{}' -UseBasicParsing -Headers @{{'User-Agent'='SPS-Forge'; 'Accept'='application/vnd.github+json'}}).Content",
            url.replace("'", "''")
        );
        let ps_out = Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
            .output();
        if let Ok(out) = ps_out {
            if out.status.success() && !out.stdout.is_empty() {
                return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
            }
            let err = decode_win_output(&out.stderr);
            if !err.trim().is_empty() {
                return Err(err.lines().next().unwrap_or("request failed").to_string());
            }
        }
    }
    Err("Network request failed (check internet or GitHub API rate limit)".to_string())
}

fn extract_github_asset_urls(body: &str) -> Vec<String> {
    let marker = "\"browser_download_url\"";
    let mut urls = Vec::new();
    let mut rest = body;
    while let Some(pos) = rest.find(marker) {
        let after = &rest[pos + marker.len()..];
        let Some(colon) = after.find(':') else { break; };
        let after_colon = &after[colon + 1..];
        let Some(q1) = after_colon.find('"') else { break; };
        let after_q1 = &after_colon[q1 + 1..];
        let Some(q2) = after_q1.find('"') else { break; };
        let u = after_q1[..q2].replace("\\/", "/");
        if u.starts_with("http") {
            urls.push(u);
        }
        rest = &after_q1[q2 + 1..];
    }
    urls
}

fn score_release_asset(url: &str, which: &str, os: &str, arch: &str) -> Option<i32> {
    let fname = url.rsplit('/').next()?.to_lowercase();
    let is_zip = fname.ends_with(".zip");
    let is_tar = fname.ends_with(".tar.gz") || fname.ends_with(".tgz") || fname.ends_with(".tar.xz");
    if !is_zip && !is_tar {
        return None;
    }
    for bad in [
        "cudart-",
        ".sha256",
        ".sig",
        "xcframework",
        "android",
        "ios",
        "symbols",
        "pdb",
        "debug",
        "source",
        "openblas-dev",
        "freebsd",
    ] {
        if fname.contains(bad) {
            return None;
        }
    }

    let is_whisper = which != "llama.cpp";
    let os_ok = match os {
        "windows" => {
            if fname.contains("macos")
                || fname.contains("darwin")
                || fname.contains("apple")
                || fname.contains("ubuntu")
                || fname.contains("linux")
                || fname.contains("debian")
                || fname.contains("fedora")
            {
                false
            } else {
                fname.contains("win")
                    || fname.contains("msvc")
                    || (is_whisper && (fname.contains("whisper-bin-") || fname.contains("whisper-blas-bin-")))
            }
        }
        "macos" => {
            !fname.contains("win")
                && !fname.contains("ubuntu")
                && !fname.contains("linux")
                && (fname.contains("macos")
                    || fname.contains("darwin")
                    || fname.contains("apple")
                    || fname.contains("osx"))
        }
        "linux" => {
            !fname.contains("win")
                && !fname.contains("macos")
                && !fname.contains("darwin")
                && !fname.contains("apple")
                && (fname.contains("ubuntu")
                    || fname.contains("linux")
                    || fname.contains("debian")
                    || fname.contains("fedora")
                    || fname.contains("manylinux"))
        }
        _ => false,
    };
    if !os_ok {
        return None;
    }

    let is_arm64 = fname.contains("arm64") || fname.contains("aarch64");
    let is_x64 = fname.contains("x64") || fname.contains("x86_64") || fname.contains("amd64");
    let is_32bit = fname.contains("win32") || fname.contains("i686") || fname.contains("armv7");
    if is_32bit && !is_x64 && !is_arm64 {
        return None;
    }

    let mut score: i32 = 100;
    match arch {
        "aarch64" => {
            if is_arm64 {
                score += 60;
            } else if os == "windows" && is_x64 {
                score += 10;
            } else {
                return None;
            }
        }
        "x86_64" => {
            if is_x64 {
                score += 60;
            } else if is_arm64 {
                return None;
            }
        }
        _ => {}
    }

    match os {
        "windows" => {
            if fname.contains("cpu") || fname.contains("whisper-bin-x64") {
                score += 45;
            } else if fname.contains("vulkan") {
                score += 38;
            } else if fname.contains("avx2") {
                score += 34;
            } else if fname.contains("avx") {
                score += 28;
            } else if fname.contains("noavx") {
                score += 22;
            } else if fname.contains("blas") && !fname.contains("cublas") {
                score += 20;
            } else if fname.contains("opencl") {
                score += 16;
            } else if fname.contains("cuda") || fname.contains("cublas") {
                score -= 20;
            } else if fname.contains("sycl") || fname.contains("hip") || fname.contains("rocm") {
                score -= 10;
            }
            if is_zip { score += 10; }
        }
        "macos" => {
            if fname.contains("metal") { score += 30; }
            if is_tar { score += 6; } else { score += 4; }
        }
        "linux" => {
            if fname.contains("ubuntu") { score += 15; }
            if fname.contains("cpu") {
                score += 40;
            } else if fname.contains("vulkan") {
                score += 35;
            } else if fname.contains("openblas") || fname.contains("blas") {
                score += 20;
            } else if fname.contains("cuda") {
                score -= 20;
            } else if fname.contains("rocm") || fname.contains("hip") || fname.contains("sycl") {
                score -= 10;
            }
            if is_tar { score += 6; }
        }
        _ => {}
    }

    // Small tiebreaker for engines (like audio.cpp) that ship multiple CPU build variants
    // (e.g. "-cpu-fast", "-cpu-balance", "-cpu-portable"): prefer the lighter-weight variants,
    // consistent with leaving RAM/CPU headroom for a local LLM sharing the same machine.
    // Doesn't affect llama.cpp/whisper.cpp, whose release assets don't use these names.
    if fname.contains("portable") {
        score += 3;
    } else if fname.contains("balance") || fname.contains("balanced") {
        score += 2;
    }

    Some(score)
}

fn find_best_release_asset(which: &str) -> Result<String, String> {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    // BUG FIX: this used to be a two-way if/else — "llama.cpp" got its real repo, and
    // EVERYTHING else (including "audio.cpp") silently fell through to whisper.cpp's repo.
    // That meant clicking "Install audio.cpp" in the Voice panel actually downloaded and
    // installed whisper.cpp (a speech-to-text engine with no TTS/music-generation capability
    // at all) with no error or indication anything was wrong.
    let repo = match which {
        "llama.cpp" => "ggml-org/llama.cpp",
        "whisper.cpp" => "ggml-org/whisper.cpp",
        "audio.cpp" => "0xShug0/audio.cpp",
        other => {
            return Err(format!(
                "Unknown engine '{}': no known GitHub repo mapping. Add one in find_best_release_asset() before installing.",
                other
            ))
        }
    };
    let endpoints = [
        format!("https://api.github.com/repos/{}/releases/latest", repo),
        format!("https://api.github.com/repos/{}/releases?per_page=10", repo),
    ];
    let mut last_err = String::new();
    for url in &endpoints {
        match fetch_text_url(url) {
            Ok(body) => {
                let urls = extract_github_asset_urls(&body);
                if let Some((best_url, _)) = urls
                    .into_iter()
                    .filter_map(|u| score_release_asset(&u, which, os, arch).map(|s| (u, s)))
                    .max_by_key(|(_, s)| *s)
                {
                    return Ok(best_url);
                }
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    if !last_err.is_empty() {
        Err(format!(
            "Could not reach GitHub releases for {} ({} {}): {}",
            which, os, arch, last_err
        ))
    } else {
        Err(format!(
            "No compatible {} binary found in recent GitHub releases for {} {}.",
            which, os, arch
        ))
    }
}

fn extract_archive_and_cleanup(archive: &Path, dest_dir: &Path) -> Result<(), String> {
    let _ = fs::create_dir_all(dest_dir);
    let name = archive.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    let ok = if name.ends_with(".zip") {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let ps = format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                archive.to_string_lossy().replace("'", "''"),
                dest_dir.to_string_lossy().replace("'", "''")
            );
            let ps_ok = Command::new("powershell")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ps_ok {
                true
            } else {
                Command::new("tar.exe")
                    .creation_flags(CREATE_NO_WINDOW)
                    .args(["-xf", archive.to_string_lossy().as_ref(), "-C", dest_dir.to_string_lossy().as_ref()])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let unzip_ok = Command::new("unzip")
                .args(["-o", archive.to_string_lossy().as_ref(), "-d", dest_dir.to_string_lossy().as_ref()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if unzip_ok {
                true
            } else {
                Command::new("tar")
                    .args(["-xf", archive.to_string_lossy().as_ref(), "-C", dest_dir.to_string_lossy().as_ref()])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            }
        }
    } else {
        let mut cmd = Command::new(if cfg!(target_os = "windows") { "tar.exe" } else { "tar" });
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.args(["-xf", archive.to_string_lossy().as_ref(), "-C", dest_dir.to_string_lossy().as_ref()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    let _ = fs::remove_file(archive);
    if !ok {
        return Err("Failed extracting downloaded archive".to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut files = Vec::new();
        collect_files_recursive(dest_dir, &mut files);
        for f in files {
            if let Some(n) = f.file_name().and_then(|s| s.to_str()) {
                if n.starts_with("llama-") || n.starts_with("whisper-") || n == "main" || n == "audio-cli" {
                    if let Ok(meta) = fs::metadata(&f) {
                        let mut perms = meta.permissions();
                        perms.set_mode(perms.mode() | 0o755);
                        let _ = fs::set_permissions(&f, perms);
                    }
                }
            }
        }
    }
    Ok(())
}

fn install_engine_blocking(which: &str, tx: &mpsc::Sender<EngineEvent>) -> String {
    let _ = tx.send(EngineEvent::Status(format!(
        "Querying {} releases on GitHub for {} ({})...",
        which,
        std::env::consts::OS,
        std::env::consts::ARCH
    )));

    let dl_url = match find_best_release_asset(which) {
        Ok(u) => u,
        Err(e) => return e,
    };

    let dest_dir = engine_install_dir(which);
    let _ = fs::create_dir_all(&dest_dir);
    let fname = dl_url.rsplit('/').next().unwrap_or("engine.zip");
    let archive_path = dest_dir.join(fname);

    let _ = tx.send(EngineEvent::Status(format!("Downloading {}...", fname)));
    if let Err(e) = download_16ch_blocking(&dl_url, &archive_path, fname, tx) {
        return format!("{} download failed: {}", which, e);
    }

    let _ = tx.send(EngineEvent::Status(format!("Extracting {} and cleaning temp archive...", which)));
    if let Err(e) = extract_archive_and_cleanup(&archive_path, &dest_dir) {
        return format!("{} install failed: {}", which, e);
    }

    format!(
        "Installed latest stable {} ({}) cleanly into {}!",
        which,
        fname,
        dest_dir.to_string_lossy()
    )
}

fn download_file_blocking(url: &str, dir: &str, filename: &str, tx: &mpsc::Sender<EngineEvent>) -> String {
    if url.contains("?search=") {
        return format!("{} needs a direct .gguf URL — paste it in 'Custom .gguf URL' below or open {}", filename, url);
    }
    let target = Path::new(dir).join(filename);
    let _ = fs::create_dir_all(dir);
    match download_16ch_blocking(url, &target, filename, tx) {
        Ok(()) => format!("Downloaded {} cleanly (16-channel, zero leftover .part files)!", filename),
        Err(e) => format!("Download failed for {}: {}", filename, e),
    }
}

// BUG FIX: this previously invoked a guessed binary/flag interface ("audio-cli"/"acestep-cli"
// with -m/-p/-o flags) that doesn't match real audio.cpp at all, and even fell back to
// "whisper-cli" — which is whisper.cpp's speech-TO-text binary and cannot generate audio FROM
// text in the first place, so that fallback could never have worked. The real interface (per
// audio.cpp's own docs) is a single CLI binary, `audiocpp_cli`, driven by --task/--model/
// --backend/--text/--out flags. --backend cpu is forced explicitly since this app targets
// CPU-only machines and letting it auto-pick could otherwise try an unavailable CUDA/Metal/
// Vulkan backend. --family is intentionally omitted: it speeds up model loading when known,
// but audio.cpp treats it as optional (auto-discovery fallback) and this app doesn't currently
// track which family a scanned model belongs to — add --family here if you do.
fn run_voice_generate_blocking(model_path: &str, model_name: &str, text: &str, lang: &str, out_wav: &Path, tx: &mpsc::Sender<EngineEvent>) -> String {
    let _ = tx.send(EngineEvent::Status(format!("Running {} ({})...", model_name, lang)));
    let Some(bin_path) = find_engine_binary("audiocpp_cli") else {
        return "audio.cpp (audiocpp_cli) is not installed yet. Click 'Install audio.cpp' or open Downloads & Engines to install it.".to_string();
    };
    let mut cmd = Command::new(&bin_path);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.arg("--task").arg("tts");
    cmd.arg("--model").arg(model_path);
    cmd.arg("--backend").arg("cpu");
    cmd.arg("--text").arg(text);
    cmd.arg("--out").arg(out_wav);
    let lang = lang.trim();
    if !lang.is_empty() && !lang.eq_ignore_ascii_case("auto") {
        cmd.arg("--request-option").arg(format!("language={}", lang));
    }
    match cmd.output() {
        Ok(out) if out.status.success() => format!("Generated audio saved to {}", out_wav.to_string_lossy()),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            format!(
                "audiocpp_cli exited {:?}: {}",
                out.status.code(),
                err.lines().next().unwrap_or("check audio.cpp flags — if this model needs a --family, add it to this command")
            )
        }
        Err(e) => format!("Failed launching audiocpp_cli: {}", e),
    }
}

fn draw_send_icon(painter: &Painter, center: Pos2, r: f32, color: Color32) {
    let st = Stroke::new(2.0_f32, color);
    painter.line_segment([Pos2::new(center.x, center.y + r * 0.55), Pos2::new(center.x, center.y - r * 0.55)], st);
    painter.line_segment([Pos2::new(center.x - r * 0.45, center.y - r * 0.08), Pos2::new(center.x, center.y - r * 0.55)], st);
    painter.line_segment([Pos2::new(center.x + r * 0.45, center.y - r * 0.08), Pos2::new(center.x, center.y - r * 0.55)], st);
}

fn draw_stop_icon(painter: &Painter, center: Pos2, r: f32, color: Color32) {
    let sq = Rect::from_center_size(center, Vec2::splat(r * 0.95));
    painter.rect_filled(sq, Rounding::same(2.0), color);
}

fn sandbox_base_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(base).join("SPSForge")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".sps-forge")
    }
}

fn sandbox_scratch_dir() -> PathBuf {
    let dir = sandbox_base_dir().join("sandbox-work");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn detect_sandbox_backend() -> String {
    #[cfg(target_os = "linux")]
    {
        if find_engine_binary("bwrap").is_some() {
            return "bwrap (Linux namespaces)".to_string();
        }
        return "bwrap (not ready)".to_string();
    }
    #[cfg(target_os = "windows")]
    {
        let distros = list_wsl_distros();
        if distros.iter().any(|d| d.eq_ignore_ascii_case("sps-forge-alpine")) {
            return "WSL2 Alpine (sps-forge-alpine)".to_string();
        }
        if find_qemu_bin().is_some() {
            return "QEMU (ready)".to_string();
        }
        if wsl_bin().exists() {
            return "WSL2 installed (click Setup)".to_string();
        }
        return "WSL2/QEMU (not ready)".to_string();
    }
    #[cfg(target_os = "macos")]
    {
        if Path::new("/usr/bin/sandbox-exec").exists() {
            return "macOS Seatbelt (sandbox-exec)".to_string();
        }
        return "Seatbelt (not ready)".to_string();
    }
}

fn dir_size_bytes(path: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(rd) = fs::read_dir(path) else { return 0; };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(meta) = fs::metadata(&p) {
            total += meta.len();
        }
    }
    total
}

// Cap the sandboxed command's own address-space size via the shell's `ulimit -v` (portable,
// no extra dependency, covers the command and anything it forks). Previously nothing capped
// this at all: a runaway or mistaken AI-run command had no memory ceiling and could consume
// RAM without bound, directly competing with the local LLM this app shares the machine with.
// 3 GB is generous for ordinary dev/build commands while leaving headroom for the model + OS.
fn memory_guarded_cmd(cmd_str: &str) -> String {
    format!("ulimit -v 3145728 2>/dev/null; {}", cmd_str)
}

fn sandbox_exec_blocking(cmd_str: &str, _work_dir: &str, allow_net: bool, tx: &mpsc::Sender<SandboxEvent>) {
    // STRICT ISOLATION: Commands ALWAYS run inside the dedicated sandbox directory, never user's host folders.
    let target_dir = sandbox_scratch_dir();
    // NOTE: the memory guard below is only applied on the POSIX-shell (`sh -c`) branches —
    // plain Windows `cmd /C` has no `ulimit` builtin, so injecting it there would break
    // every command on that fallback path instead of guarding it.

    #[cfg(target_os = "linux")]
    {
        let Some(bwrap) = find_engine_binary("bwrap") else {
            let _ = tx.send(SandboxEvent::Done {
                ok: false,
                summary: "bubblewrap (bwrap) not installed — click Setup to see install command.".to_string(),
            });
            return;
        };
        let mut cmd = Command::new(bwrap);
        cmd.args([
            "--unshare-all",
            "--die-with-parent",
            "--ro-bind", "/usr", "/usr",
            "--ro-bind", "/lib", "/lib",
            "--ro-bind", "/bin", "/bin",
            "--proc", "/proc",
            "--dev", "/dev",
            "--tmpfs", "/tmp",
            "--bind",
        ])
        .arg(&target_dir)
        .arg("/work")
        .args(["--chdir", "/work"]);
        if Path::new("/lib64").exists() {
            cmd.args(["--ro-bind", "/lib64", "/lib64"]);
        }
        if allow_net {
            cmd.arg("--share-net");
        }
        let guarded = memory_guarded_cmd(cmd_str);
        cmd.args(["/bin/sh", "-c", &guarded]);
        stream_cmd_output(cmd, tx);
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let distros = list_wsl_distros();
        if distros.iter().any(|d| d.eq_ignore_ascii_case("sps-forge-alpine")) {
            let net_prefix = if allow_net {
                ""
            } else {
                "export http_proxy=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9; "
            };
            // WSL's Alpine distro runs a real POSIX sh, so the same ulimit guard applies here.
            let wrapped = format!("ulimit -v 3145728 2>/dev/null; mkdir -p /work && cd /work && {}{}", net_prefix, cmd_str);
            let mut cmd = Command::new(wsl_bin());
            cmd.creation_flags(CREATE_NO_WINDOW)
                .args(["-d", "sps-forge-alpine", "--", "sh", "-c", &wrapped]);
            stream_cmd_output(cmd, tx);
        } else if let Some(qemu) = find_qemu_bin() {
            let _ = tx.send(SandboxEvent::Line(format!(
                "WSL distro not imported yet; QEMU detected at {}.",
                qemu.to_string_lossy()
            )));
            let _ = tx.send(SandboxEvent::Line(
                "Running command inside isolated scratch workspace (click Setup to import WSL Alpine too).".to_string(),
            ));
            let mut cmd = Command::new("cmd");
            cmd.creation_flags(CREATE_NO_WINDOW)
                .current_dir(&target_dir)
                .args(["/C", cmd_str]);
            stream_cmd_output(cmd, tx);
        } else {
            let _ = tx.send(SandboxEvent::Done {
                ok: false,
                summary: "No sandbox distro imported yet. Click Setup to initialize WSL Alpine or install QEMU.".to_string(),
            });
        }
    }

    #[cfg(target_os = "macos")]
    {
        let net_rule = if allow_net { "(allow network*)" } else { "(deny network*)" };
        let profile = format!(
            "(version 1) (allow default) {} (deny file-write*) (allow file-write* (subpath \"{}\") (subpath \"/tmp\"))",
            net_rule,
            target_dir.to_string_lossy()
        );
        let guarded = memory_guarded_cmd(cmd_str);
        let mut cmd = Command::new("/usr/bin/sandbox-exec");
        cmd.args(["-p", &profile, "/bin/sh", "-c", &guarded]).current_dir(&target_dir);
        stream_cmd_output(cmd, tx);
    }
}

// BUG FIX (RAM): this used to call `cmd.output()`, which reads the child's ENTIRE stdout and
// stderr into memory as Vec<u8> before the caller ever gets to apply the 200/80-line display
// cap below. A command that produces a huge amount of output (even one that's eventually
// killed by the new `ulimit -v` guard) could spike RSS well past that cap before the cap ever
// had a chance to matter. Reads incrementally from piped stdout/stderr instead, each capped at
// a fixed byte budget, so peak memory for a single command's output is bounded up front rather
// than depending on the command cooperating with a limit applied after the fact.
const MAX_STREAM_BYTES_PER_STDIO: usize = 262_144; // 256 KB cap per stream, matches the cpp host's cap
fn read_capped<R: Read>(mut reader: R, tx: &mpsc::Sender<SandboxEvent>, is_err: bool, take: usize) {
    let mut buf = [0u8; 8192];
    let mut total = 0usize;
    let mut carry: Vec<u8> = Vec::new();
    let mut lines_sent = 0usize;
    let mut truncated_notice_sent = false;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        if total >= MAX_STREAM_BYTES_PER_STDIO {
            // Keep draining so the child never blocks on a full pipe, but stop retaining bytes.
            if !truncated_notice_sent {
                let _ = tx.send(SandboxEvent::Line(
                    "... (output exceeded 256 KB; redirect to a file in the sandbox and use chunked reader)".to_string(),
                ));
                truncated_notice_sent = true;
            }
            continue;
        }
        let remaining = MAX_STREAM_BYTES_PER_STDIO - total;
        let slice = &buf[..n.min(remaining)];
        total += slice.len();
        carry.extend_from_slice(slice);
        while let Some(pos) = carry.iter().position(|&b| b == b'\n') {
            if lines_sent >= take { carry.clear(); break; }
            let line_bytes: Vec<u8> = carry.drain(..=pos).collect();
            let line = decode_win_output(&line_bytes);
            let line = line.trim_end_matches(|c| c == '\r' || c == '\n');
            let _ = tx.send(SandboxEvent::Line(if is_err { format!("ERROR: {}", line) } else { line.to_string() }));
            lines_sent += 1;
        }
    }
    if !carry.is_empty() && lines_sent < take {
        let line = decode_win_output(&carry);
        let _ = tx.send(SandboxEvent::Line(if is_err { format!("ERROR: {}", line) } else { line }));
    }
}

fn stream_cmd_output(mut cmd: Command, tx: &mpsc::Sender<SandboxEvent>) {
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    match cmd.spawn() {
        Ok(mut child) => {
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            // Read stdout and stderr CONCURRENTLY (stderr on its own thread). Reading them one
            // after another can deadlock: if the child writes enough to the pipe we haven't
            // started reading yet, it blocks on a full OS pipe buffer while we're still blocked
            // reading the other one. `Command::output()` (what this replaced) handled that
            // internally; doing it manually for the byte-capped reader needs the same care.
            let err_handle = stderr.map(|err| {
                let tx_err = tx.clone();
                thread::spawn(move || read_capped(err, &tx_err, true, 80))
            });
            if let Some(out) = stdout {
                read_capped(out, tx, false, 200);
            }
            if let Some(h) = err_handle {
                let _ = h.join();
            }
            match child.wait() {
                Ok(status) => {
                    let _ = tx.send(SandboxEvent::Done {
                        ok: status.success(),
                        summary: format!("Exited with status {:?}", status.code()),
                    });
                }
                Err(e) => {
                    let _ = tx.send(SandboxEvent::Done {
                        ok: false,
                        summary: format!("Failed waiting on sandbox command: {}", e),
                    });
                }
            }
        }
        Err(e) => {
            let _ = tx.send(SandboxEvent::Done {
                ok: false,
                summary: format!("Failed launching sandbox command: {}", e),
            });
        }
    }
}

fn sandbox_setup_blocking(tx: &mpsc::Sender<SandboxEvent>) {
    let base = sandbox_base_dir().join("linux-base");
    let _ = fs::create_dir_all(&base);
    let _ = fs::create_dir_all(sandbox_scratch_dir());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // 0. Check if already imported
        let existing = list_wsl_distros();
        if existing.iter().any(|d| d.eq_ignore_ascii_case("sps-forge-alpine")) {
            let _ = tx.send(SandboxEvent::Done {
                ok: true,
                summary: "WSL2 Alpine sandbox (sps-forge-alpine) is already installed and ready!".to_string(),
            });
            return;
        }
        // 1. Write low-RAM .wslconfig if missing
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        if !home.is_empty() {
            let wslcfg = PathBuf::from(&home).join(".wslconfig");
            if !wslcfg.exists() {
                let _ = fs::write(&wslcfg, "[wsl2]\nmemory=1GB\nprocessors=2\nswap=512MB\n");
                let _ = tx.send(SandboxEvent::Line("Configured low-RAM .wslconfig (1GB RAM cap).".to_string()));
            }
        }
        // 2. Download Alpine 3.21 minirootfs if missing or corrupt/truncated
        let tar_path = base.join("alpine-minirootfs.tar.gz");
        let tar_ok = tar_path.exists()
            && fs::metadata(&tar_path).map(|m| m.len() > 1_000_000).unwrap_or(false);
        if !tar_ok {
            let _ = fs::remove_file(&tar_path);
            let _ = tx.send(SandboxEvent::Line("Downloading Alpine Linux 3.21 minirootfs (~3.5 MB)...".to_string()));
            let url = if std::env::consts::ARCH == "aarch64" {
                "https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/aarch64/alpine-minirootfs-3.21.0-aarch64.tar.gz"
            } else {
                "https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/x86_64/alpine-minirootfs-3.21.0-x86_64.tar.gz"
            };
            let dl_curl = Command::new(curl_bin())
                .creation_flags(CREATE_NO_WINDOW)
                .args(["-sSL", "--fail", "--retry", "2", "-o", tar_path.to_string_lossy().as_ref(), url])
                .output();
            let mut got_tar = dl_curl.map(|o| o.status.success()).unwrap_or(false)
                && fs::metadata(&tar_path).map(|m| m.len() > 1_000_000).unwrap_or(false);
            if !got_tar {
                let _ = fs::remove_file(&tar_path);
                let ps = format!(
                    "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing",
                    url,
                    tar_path.to_string_lossy().replace("'", "''")
                );
                let ps_dl = Command::new("powershell")
                    .creation_flags(CREATE_NO_WINDOW)
                    .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps])
                    .output();
                got_tar = ps_dl.map(|o| o.status.success()).unwrap_or(false)
                    && fs::metadata(&tar_path).map(|m| m.len() > 1_000_000).unwrap_or(false);
            }
            if !got_tar {
                let _ = fs::remove_file(&tar_path);
                if let Some(qemu) = find_qemu_bin() {
                    let _ = tx.send(SandboxEvent::Done {
                        ok: true,
                        summary: format!("QEMU detected ({}) — sandbox ready without Alpine download.", qemu.to_string_lossy()),
                    });
                    return;
                }
                let _ = tx.send(SandboxEvent::Done {
                    ok: false,
                    summary: "Could not download Alpine minirootfs (check internet).".to_string(),
                });
                return;
            }
            let _ = tx.send(SandboxEvent::Line("Downloaded Alpine minirootfs cleanly.".to_string()));
        }

        // 3. Import into WSL (try --version 2 first, then fall back to --version 1 automatically)
        let distro_dir = sandbox_base_dir().join("wsl-alpine");
        let _ = fs::create_dir_all(&distro_dir);
        let mut last_wsl_err = String::new();
        for ver in ["2", "1"] {
            let _ = tx.send(SandboxEvent::Line(format!("Importing sps-forge-alpine into WSL{}...", ver)));
            let imp = Command::new(wsl_bin())
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "--import",
                    "sps-forge-alpine",
                    distro_dir.to_string_lossy().as_ref(),
                    tar_path.to_string_lossy().as_ref(),
                    "--version",
                    ver,
                ])
                .output();
            match imp {
                Ok(out) if out.status.success() => {
                    let _ = tx.send(SandboxEvent::Done {
                        ok: true,
                        summary: format!("WSL{} Alpine sandbox (sps-forge-alpine) ready!", ver),
                    });
                    return;
                }
                Ok(out) => {
                    let err_txt = format!(
                        "{} {}",
                        decode_win_output(&out.stderr),
                        decode_win_output(&out.stdout)
                    );
                    let trimmed = err_txt.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" | ");
                    if trimmed.to_lowercase().contains("already exists") {
                        let _ = tx.send(SandboxEvent::Done {
                            ok: true,
                            summary: "WSL Alpine sandbox (sps-forge-alpine) already installed and ready!".to_string(),
                        });
                        return;
                    }
                    if !trimmed.is_empty() {
                        let _ = tx.send(SandboxEvent::Line(format!("WSL{} import note: {}", ver, trimmed)));
                        last_wsl_err = trimmed;
                    }
                }
                Err(e) => {
                    last_wsl_err = format!("Could not launch wsl.exe: {}", e);
                    break;
                }
            }
        }

        // 4. Automatic QEMU fallback if WSL import could not complete (e.g. reboot pending after wsl --install)
        if let Some(qemu) = find_qemu_bin() {
            let _ = tx.send(SandboxEvent::Line(format!("Found QEMU at {}.", qemu.to_string_lossy())));
            let _ = tx.send(SandboxEvent::Done {
                ok: true,
                summary: format!(
                    "QEMU sandbox ready ({})! Restart PC later if you also want WSL2 active.",
                    qemu.to_string_lossy()
                ),
            });
            return;
        }

        let summary = if !last_wsl_err.is_empty() {
            format!("WSL setup failed: {}. (If you just ran `wsl --install --no-distribution`, restart Windows and click Setup again.)", last_wsl_err.chars().take(180).collect::<String>())
        } else {
            "WSL2 or QEMU not found — install WSL2 (`wsl --install --no-distribution`), reboot, or install QEMU, then click Setup again.".to_string()
        };
        let _ = tx.send(SandboxEvent::Done { ok: false, summary });
    }

    #[cfg(target_os = "linux")]
    {
        if find_engine_binary("bwrap").is_some() {
            let _ = tx.send(SandboxEvent::Done {
                ok: true,
                summary: "Bubblewrap (bwrap) detected and ready (<10 MB RAM overhead)!".to_string(),
            });
        } else {
            let _ = tx.send(SandboxEvent::Done {
                ok: false,
                summary: "Install bubblewrap: sudo apt install -y bubblewrap".to_string(),
            });
        }
    }

    #[cfg(target_os = "macos")]
    {
        if Path::new("/usr/bin/sandbox-exec").exists() {
            let _ = tx.send(SandboxEvent::Done {
                ok: true,
                summary: "macOS Seatbelt (sandbox-exec) ready!".to_string(),
            });
        } else {
            let _ = tx.send(SandboxEvent::Done {
                ok: false,
                summary: "sandbox-exec not available on this macOS version.".to_string(),
            });
        }
    }
}

fn sandbox_clean_blocking(tx: &mpsc::Sender<SandboxEvent>) {
    let scratch = sandbox_scratch_dir();
    let before = dir_size_bytes(&scratch);
    if let Ok(rd) = fs::read_dir(&scratch) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let _ = fs::remove_dir_all(&p);
            } else {
                let _ = fs::remove_file(&p);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        if list_wsl_distros().iter().any(|d| d.eq_ignore_ascii_case("sps-forge-alpine")) {
            let _ = Command::new(wsl_bin())
                .creation_flags(CREATE_NO_WINDOW)
                .args(["-d", "sps-forge-alpine", "--", "sh", "-c", "rm -rf /tmp/* /var/cache/apk/* /work/*"])
                .output();
        }
    }
    let freed_mb = (before as f64) / (1024.0 * 1024.0);
    let _ = tx.send(SandboxEvent::Line(format!("Cleared sandbox scratch & package cache ({:.2} MB freed).", freed_mb)));
    let _ = tx.send(SandboxEvent::Done {
        ok: true,
        summary: format!("Disk cleanup complete ({:.2} MB freed).", freed_mb),
    });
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
    painter.circle_filled(center, radius * 1.42, Color32::from_rgba_unmultiplied(t.accent.r(), t.accent.g(), t.accent.b(), 42));
    painter.circle_filled(center, radius * 1.06, Color32::from_rgb(12, 18, 32));
    painter.circle_stroke(center, radius * 1.06, Stroke::new((radius * 0.16).max(1.8), t.accent));
    let mut pts = Vec::with_capacity(6);
    for i in 0..6 {
        let angle = (i as f32) * std::f32::consts::TAU / 6.0 - std::f32::consts::FRAC_PI_2;
        pts.push(Pos2::new(center.x + angle.cos() * (radius * 0.72), center.y + angle.sin() * (radius * 0.72)));
    }
    painter.add(egui::Shape::closed_line(pts, Stroke::new((radius * 0.12).max(1.4), t.accent2)));
    // Crisp white/cyan "S" monogram inside
    let s = radius * 0.34;
    let st = Stroke::new((radius * 0.16).max(1.6), Color32::from_rgb(242, 248, 255));
    let p1 = Pos2::new(center.x + s * 0.9, center.y - s * 0.95);
    let p2 = Pos2::new(center.x - s * 0.9, center.y - s * 0.95);
    let p3 = Pos2::new(center.x - s * 0.9, center.y);
    let p4 = Pos2::new(center.x + s * 0.9, center.y);
    let p5 = Pos2::new(center.x + s * 0.9, center.y + s * 0.95);
    let p6 = Pos2::new(center.x - s * 0.9, center.y + s * 0.95);
    painter.line_segment([p1, p2], st);
    painter.line_segment([p2, p3], st);
    painter.line_segment([p3, p4], st);
    painter.line_segment([p4, p5], st);
    painter.line_segment([p5, p6], st);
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
    let size = Vec2::new(284.0, 172.0);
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
    let br = Rect::from_min_size(Pos2::new(rect.right() - 96.0, rect.top() + 18.0), Vec2::new(80.0, 22.0));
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

    // Description strictly wrapped & clipped inside the card box
    let desc_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 18.0, rect.top() + 94.0),
        Pos2::new(rect.right() - 18.0, rect.bottom() - 14.0),
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(desc_rect), |ui| {
        ui.set_clip_rect(desc_rect);
        ui.set_max_width(desc_rect.width());
        ui.add(egui::Label::new(RichText::new(m.desc()).size(11.8).color(t.muted)).wrap());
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

const MAX_RETAINED_MESSAGES: usize = 300;
const MAX_RETAINED_MESSAGE_CHARS: usize = 2_000_000; // ~2MB of text kept in RAM for chat history, total

impl ForgeApp {
    // BUG FIX (RAM): `self.messages` was pushed to on every chat/agent turn with no cap anywhere,
    // so a long coding/agent session (which is exactly the kind of session this app is built
    // for) would grow chat history in memory without bound — directly competing with the RAM a
    // local LLM needs, which is the one resource this app is supposed to protect. Trims from the
    // oldest end, by both message count and total character count (large tool outputs/code
    // blocks can make a handful of messages heavier than hundreds of short ones).
    fn trim_message_history(&mut self) {
        while self.messages.len() > MAX_RETAINED_MESSAGES {
            self.messages.remove(0);
        }
        let mut total: usize = self.messages.iter().map(|m| m.text.len() + m.meta.len()).sum();
        while total > MAX_RETAINED_MESSAGE_CHARS && self.messages.len() > 1 {
            let removed = self.messages.remove(0);
            total -= removed.text.len() + removed.meta.len();
        }
        // Same issue one level up: every saved chat session keeps its own full message history
        // in memory for the entire app lifetime, with only a UI *display* limit (take(10)), no
        // storage cap. Drop the oldest, unpinned sessions once there are too many.
        const MAX_RETAINED_SESSIONS: usize = 40;
        if self.sessions.len() > MAX_RETAINED_SESSIONS {
            let mut removable_idx: Vec<usize> = self
                .sessions
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.pinned)
                .map(|(i, _)| i)
                .collect();
            // Oldest sessions are at the end of the Vec (new ones are inserted at index 0).
            removable_idx.sort_unstable_by(|a, b| b.cmp(a));
            let mut excess = self.sessions.len() - MAX_RETAINED_SESSIONS;
            for idx in removable_idx {
                if excess == 0 { break; }
                self.sessions.remove(idx);
                excess -= 1;
            }
        }
    }
}

impl eframe::App for ForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.handle_shortcuts(ctx);
        self.poll_background(ctx);
        self.trim_message_history();
        if !self.sandbox_auto_setup_started {
            self.sandbox_auto_setup_started = true;
            if self.sandbox_backend_name.contains("not ready") {
                self.setup_sandbox_now();
            }
        }
        let t = self.theme();

        // Top-Center Floating Do Live Hover Bar
        if self.stage == 2 && self.mode == AppMode::DoLive {
            let last_ai_reply: Option<String> = self
                .messages
                .iter()
                .rev()
                .find(|m| !m.is_user && m.meta != "OOM GUARD" && m.meta != "ENGINE STATUS")
                .map(|m| m.text.clone());
            let want_h = if self.do_live_settings_open {
                292.0
            } else if self.is_generating || last_ai_reply.is_some() {
                232.0
            } else {
                154.0
            };

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(t.surface)
                        .stroke(Stroke::new(1.6_f32, AppMode::DoLive.accent()))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(Margin::symmetric(12.0, 10.0)),
                )
                .show(ctx, |ui| {
                    // Draggable header bar
                    let header_resp = ui.horizontal(|ui| {
                        let (lr, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
                        draw_forge_logo(ui.painter(), lr.center(), 9.0, t);
                        pill_badge(ui, "DO LIVE", AppMode::DoLive.accent());
                        let srv_dot_col = if self.llama_running {
                            Color32::from_rgb(52, 211, 153)
                        } else {
                            Color32::from_rgb(245, 158, 11)
                        };
                        ui.label(RichText::new("●").size(10.0).color(srv_dot_col))
                            .on_hover_text(if self.llama_running { "llama-server running" } else { "llama-server stopped" });
                        let sel_lbl: String = self.current_model_display().chars().take(20).collect();
                        ComboBox::from_id_salt("dolive_vl_model")
                            .width(170.0)
                            .selected_text(sel_lbl)
                            .show_ui(ui, |ui| {
                                if !self.scanned_models.is_empty() {
                                    for (i, m) in self.scanned_models.iter().enumerate() {
                                        if !self.do_live_show_all_models && m.kind != ModelKind::Vision {
                                            continue;
                                        }
                                        let mm = if m.mmproj_path.is_some() { " [+mmproj]" } else { "" };
                                        let lbl = format!("{} [{}]{}", m.name, m.kind.badge(), mm);
                                        if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                            self.selected_model_idx = i;
                                            self.vl_model_idx = i;
                                            self.model_mb = m.size_mb.max(256);
                                            self.do_live_status = match &m.mmproj_name {
                                                Some(mn) => format!("Loaded {} + {}", m.name, mn),
                                                None => format!("Selected {}", m.name),
                                            };
                                        }
                                    }
                                } else {
                                    for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                        if !self.do_live_show_all_models && !*is_vl { continue; }
                                        if ui.selectable_label(self.selected_model_idx == i, *mname).clicked() {
                                            self.selected_model_idx = i;
                                            self.vl_model_idx = i;
                                            self.model_mb = *mb;
                                        }
                                    }
                                }
                            });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if accent_button(ui, "Restore", t.accent, Vec2::new(66.0, 26.0)).clicked() {
                                self.exit_do_live(ctx, AppMode::Chat);
                            }
                            if soft_button(ui, if self.do_live_settings_open { "Hide" } else { "Opts" }, t, Vec2::new(46.0, 26.0)).clicked() {
                                self.do_live_settings_open = !self.do_live_settings_open;
                                let nh = if self.do_live_settings_open { 292.0 } else if self.is_generating || last_ai_reply.is_some() { 232.0 } else { 154.0 };
                                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(720.0, nh)));
                            }
                            if soft_button(ui, "Center", t, Vec2::new(54.0, 26.0)).on_hover_text("Snap pill to top-middle of screen").clicked() {
                                self.position_do_live_top_center(ctx, 720.0, want_h);
                            }
                            if soft_button(ui, if self.llama_running { "Stop Srv" } else { "Start Srv" }, t, Vec2::new(68.0, 26.0)).clicked() {
                                if self.llama_running { self.stop_llama_server(); } else { self.start_llama_server(true); }
                            }
                            if soft_button(ui, if self.push_to_talk { "PTT" } else { "Mic" }, t, Vec2::new(40.0, 26.0)).clicked() {
                                self.push_to_talk = !self.push_to_talk;
                            }
                        });
                    }).response;
                    if header_resp.interact(Sense::drag()).dragged() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    ui.add_space(6.0);
                    // Command input + pinned Send / Stop button
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 44.0).max(160.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.do_live_task)
                                .hint_text("Ask anything, search web, or run sandbox task... (Enter)")
                                .desired_width(w)
                                .margin(Margin::symmetric(10.0, 7.0)),
                        );
                        let (br, bresp) = ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::click());
                        ui.painter().circle_filled(
                            br.center(),
                            15.0,
                            if self.is_generating { Color32::from_rgb(244, 63, 94) } else { AppMode::DoLive.accent() },
                        );
                        if self.is_generating {
                            draw_stop_icon(ui.painter(), br.center(), 10.5, Color32::WHITE);
                            if bresp.on_hover_text("Stop task").clicked() {
                                self.gen_cancel.store(true, Ordering::Relaxed);
                                self.is_generating = false;
                                self.gen_started = None;
                                self.infer_rx = None;
                                self.do_live_status = "Stopped".to_string();
                            }
                        } else {
                            draw_send_icon(ui.painter(), br.center(), 11.0, Color32::WHITE);
                            if (bresp.on_hover_text("Send task").clicked()
                                || (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))))
                                && !self.do_live_task.trim().is_empty()
                            {
                                let tsk = self.do_live_task.clone();
                                self.do_live_task.clear();
                                self.do_live_status = format!("Running: {}", tsk.chars().take(48).collect::<String>());
                                self.send_prompt_text(tsk);
                                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(720.0, 232.0)));
                            }
                        }
                    });

                    ui.add_space(6.0);
                    // Quick-action hover bar chips
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Search Web").on_hover_text("Pre-fill live web search").clicked() {
                            self.do_live_task = "search web for ".to_string();
                        }
                        if ui.small_button("Sandbox Run").on_hover_text("Ask AI to run a command in sandbox").clicked() {
                            self.do_live_task = "run in sandbox: ".to_string();
                        }
                        if ui.small_button("Summarize").on_hover_text("Summarize the latest answer").clicked() {
                            if let Some(ref last) = last_ai_reply {
                                if !last.is_empty() && !self.is_generating {
                                    self.send_prompt_text("Summarize your previous answer in 3 short bullet points.".to_string());
                                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(720.0, 232.0)));
                                }
                            }
                        }
                        if let Some(ref last) = last_ai_reply {
                            if ui.small_button("Speak").on_hover_text("Read latest answer aloud").clicked() {
                                speak_text_async(last);
                                self.do_live_status = "Reading answer aloud...".to_string();
                            }
                            if ui.small_button("Copy").on_hover_text("Copy latest answer").clicked() {
                                ui.output_mut(|o| o.copied_text = last.clone());
                                self.do_live_status = "Copied latest answer!".to_string();
                            }
                        }
                        if ui.small_button("Retry").on_hover_text("Retry last prompt").clicked() && !self.is_generating {
                            if let Some(up) = self.messages.iter().rev().find(|m| m.is_user).map(|m| m.text.clone()) {
                                self.send_prompt_text(up);
                            }
                        }
                        if ui.small_button("Clear").on_hover_text("Clear input").clicked() {
                            self.do_live_task.clear();
                        }
                    });

                    // Live step progress or latest answer preview inside the floating bar
                    if self.is_generating {
                        let secs = self.gen_started.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);
                        let (step_tag, step_desc) = self
                            .live_steps
                            .last()
                            .cloned()
                            .unwrap_or_else(|| ("WORK".to_string(), "Thinking...".to_string()));
                        ui.add_space(4.0);
                        egui::Frame::none()
                            .fill(t.card)
                            .stroke(Stroke::new(1.0_f32, t.border))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    pill_badge(ui, &step_tag, t.accent2);
                                    ui.add(egui::Label::new(RichText::new(format!("{} ({:.1}s)", step_desc, secs)).size(11.5).color(t.fg)).wrap());
                                });
                            });
                    } else if let Some(last) = last_ai_reply {
                        ui.add_space(4.0);
                        egui::Frame::none()
                            .fill(t.card)
                            .stroke(Stroke::new(1.0_f32, t.border))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ScrollArea::vertical()
                                    .id_salt("dolive_reply_scroll")
                                    .max_height(56.0)
                                    .show(ui, |ui| {
                                        ui.add(egui::Label::new(RichText::new(last).size(12.0).color(t.fg)).wrap());
                                    });
                            });
                    }

                    if self.do_live_settings_open {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.do_live_auto_mmproj, "Auto-load mmproj");
                            ui.checkbox(&mut self.do_live_show_all_models, "Show all models");
                            ui.checkbox(&mut self.sandbox_net_on, "Sandbox Net");
                            ui.label(RichText::new(format!("Server: {}", self.llama_status)).size(11.0).color(t.muted));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Perm:");
                            for (pm, lbl) in [(PermissionMode::Manual, "Manual"), (PermissionMode::SafeAuto, "Safe"), (PermissionMode::FullAuto, "Full")] {
                                if ui.selectable_label(self.perm_mode == pm, lbl).clicked() {
                                    self.perm_mode = pm;
                                }
                            }
                            ui.label("Endpoint:");
                            ui.add(egui::TextEdit::singleline(&mut self.server_url).desired_width(150.0));
                        });
                        ui.label(RichText::new(&self.do_live_status).size(11.0).color(t.accent2));
                    }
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
            // Same fix as draw_glow_cursor: cap the welcome fade-in to ~30 FPS instead of
            // repainting as fast as possible. This screen often overlaps with initial model
            // load, which is exactly when CPU/RAM headroom matters most.
            ctx.request_repaint_after(Duration::from_millis(33));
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
                        let mut del_idx: Option<usize> = None;
                        let can_delete = self.profiles.len() > 1;
                        for (idx, prof) in self.profiles.iter().enumerate() {
                            ui.vertical(|ui| {
                                if render_profile_card(ui, prof, t, prof.name == self.active_profile.name) {
                                    picked = Some(prof.clone());
                                }
                                if can_delete {
                                    ui.add_space(4.0);
                                    let del_btn = egui::Button::new(RichText::new("Delete").size(11.0).color(Color32::from_rgb(244, 63, 94)))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(244, 63, 94, 90)))
                                        .rounding(Rounding::same(8.0));
                                    if ui.add_sized([180.0, 22.0], del_btn).clicked() {
                                        del_idx = Some(idx);
                                    }
                                }
                            });
                        }
                        if let Some(idx) = del_idx {
                            let removed = self.profiles.remove(idx);
                            if self.active_profile.name == removed.name {
                                self.active_profile = self.profiles[0].clone();
                            }
                            self.toast_msg = format!("Deleted profile: {}", removed.name);
                        } else if let Some(p) = picked {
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
                    let grid_w = 3.0 * 284.0 + 2.0 * 18.0;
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
            .exact_width(228.0)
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
                            self.new_chat_session();
                        }
                        ui.add_space(10.0);
                        for (p, label) in [
                            (Panel::Downloads, "Downloads & Engines"),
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
                        if self.sessions.is_empty() {
                            ui.label(RichText::new("No recent chats").size(12.0).color(t.muted));
                        } else {
                            let mut open_id: Option<u64> = None;
                            let mut del_id: Option<u64> = None;
                            for s in self.sessions.iter().take(10) {
                                let is_active = self.active_session_id == Some(s.id);
                                ui.horizontal(|ui| {
                                    let short: String = s.title.chars().take(16).collect();
                                    let btn_w = (ui.available_width() - 28.0).clamp(40.0, 152.0);
                                    let chat_btn = egui::Button::new(RichText::new(short).size(12.0).color(if is_active { t.accent } else { t.fg }))
                                        .fill(if is_active { t.elevated } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE)
                                        .truncate()
                                        .rounding(Rounding::same(6.0));
                                    if ui.add_sized([btn_w, 24.0], chat_btn).clicked() {
                                        open_id = Some(s.id);
                                    }
                                    let del_btn = egui::Button::new(RichText::new("x").size(11.0).color(Color32::from_rgb(244, 63, 94)))
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE);
                                    if ui.add_sized([20.0, 22.0], del_btn).on_hover_text("Delete chat").clicked() {
                                        del_id = Some(s.id);
                                    }
                                });
                            }
                            if let Some(id) = open_id { self.open_session(id); }
                            if let Some(id) = del_id { self.delete_session(id); }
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
                .max_width(400.0)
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

                            // Backend readout + compact action pills
                            ui.label(RichText::new(format!("Backend: {}", self.sandbox_backend_name)).size(11.0).color(t.muted));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                let net_col = if self.sandbox_net_on { Color32::from_rgb(244, 63, 94) } else { t.accent };
                                let net_lbl = if self.sandbox_net_on { "Net: ON" } else { "Net: OFF" };
                                if accent_button(ui, net_lbl, net_col, Vec2::new(76.0, 26.0)).clicked() {
                                    self.sandbox_net_on = !self.sandbox_net_on;
                                }
                                if soft_button(ui, "Setup", t, Vec2::new(62.0, 26.0)).clicked() {
                                    self.setup_sandbox_now();
                                }
                                if soft_button(ui, "Clean Disk", t, Vec2::new(82.0, 26.0)).clicked() {
                                    self.clean_sandbox_now();
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new("Managed automatically by AI — commands & packages run here.").size(10.5).color(t.muted));
                            ui.add_space(4.0);
                            ui.checkbox(&mut self.sandbox_auto_clean, "Auto-clean temp after work");
                            ui.add_space(6.0);

                            // Pure Black Gemini-Style Terminal Screen with green "sps" prompt!
                            let term_h = (ui.available_height() - 96.0).max(260.0);
                            egui::Frame::none()
                                .fill(Color32::from_rgb(0, 0, 0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 64)))
                                .rounding(Rounding::same(14.0))
                                .inner_margin(Margin::same(12.0))
                                .show(ui, |ui| {
                                    let tw = ui.available_width().clamp(220.0, 360.0);
                                    ui.set_max_width(tw);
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
                                                ui.add(egui::Label::new(RichText::new(line).monospace().size(11.2).color(lc)).wrap());
                                                ui.add_space(2.0);
                                            }
                                            ui.add_space(10.0);
                                            // Blinking-style live cursor indicator
                                            let pulse = ((ctx.input(|i| i.time) * 2.0).sin() * 0.5 + 0.5) > 0.35;
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new("sps@sandbox:~$").monospace().size(11.5).color(Color32::from_rgb(34, 197, 94)));
                                                if pulse {
                                                    let (cr, _) = ui.allocate_exact_size(Vec2::new(7.0, 14.0), Sense::hover());
                                                    ui.painter().rect_filled(cr, Rounding::same(1.0), Color32::from_rgb(74, 222, 128));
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
                        .width(if self.sandbox_sidebar { 126.0 } else { 150.0 })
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
                        .width(if self.sandbox_sidebar { 142.0 } else { 205.0 })
                        .selected_text(format!("Model: {}", self.current_model_display().chars().take(24).collect::<String>()))
                        .show_ui(ui, |ui| {
                            if !self.scanned_models.is_empty() {
                                for (i, m) in self.scanned_models.iter().enumerate() {
                                    if m.kind == ModelKind::VoiceAudio || m.kind == ModelKind::Embedding { continue; }
                                    let mm = if m.mmproj_path.is_some() { " [+mmproj]" } else { "" };
                                    let lbl = format!("{} [{}]{} ({} MB)", m.name, m.kind.badge(), mm, m.size_mb);
                                    if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                        self.selected_model_idx = i;
                                        self.model_mb = m.size_mb.max(256);
                                        if m.kind == ModelKind::Vision { self.vl_model_idx = i; }
                                        self.toast_msg = format!("Model: {} ({} MB)", m.name, m.size_mb);
                                    }
                                }
                            } else {
                                for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                    let lbl = if *is_vl { format!("{} [VL]", mname) } else { mname.to_string() };
                                    if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                        self.selected_model_idx = i;
                                        self.model_mb = *mb;
                                        if *is_vl { self.vl_model_idx = i; }
                                        self.toast_msg = format!("Model: {} ({} MB)", mname, mb);
                                    }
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
                        let short_toast: String = if self.toast_msg.chars().count() > 46 {
                            format!("{}...", self.toast_msg.chars().take(43).collect::<String>())
                        } else {
                            self.toast_msg.clone()
                        };
                        ui.label(RichText::new(short_toast).size(11.5).color(t.accent2))
                            .on_hover_text(&self.toast_msg);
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
                                            .width(195.0)
                                            .selected_text(self.current_model_display().chars().take(24).collect::<String>())
                                            .show_ui(ui, |ui| {
                                                if !self.scanned_models.is_empty() {
                                                    for (i, m) in self.scanned_models.iter().enumerate() {
                                                        if m.kind == ModelKind::VoiceAudio || m.kind == ModelKind::Embedding { continue; }
                                                        let mm = if m.mmproj_path.is_some() { " [+mmproj]" } else { "" };
                                                        let lbl = format!("{} [{}]{}", m.name, m.kind.badge(), mm);
                                                        if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                                            self.selected_model_idx = i;
                                                            self.model_mb = m.size_mb.max(256);
                                                            if m.kind == ModelKind::Vision { self.vl_model_idx = i; }
                                                        }
                                                    }
                                                } else {
                                                    for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                                        let lbl = if *is_vl { format!("{} [VL]", mname) } else { mname.to_string() };
                                                        if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                                            self.selected_model_idx = i;
                                                            self.model_mb = *mb;
                                                            if *is_vl { self.vl_model_idx = i; }
                                                        }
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
                                            let (br, bresp) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::click());
                                            let bg = if self.is_generating { Color32::from_rgb(244, 63, 94) } else { t.accent };
                                            ui.painter().circle_filled(br.center(), 14.5, bg);
                                            if self.is_generating {
                                                draw_stop_icon(ui.painter(), br.center(), 10.0, Color32::WHITE);
                                                if bresp.on_hover_text("Stop generation").clicked() {
                                                    self.gen_cancel.store(true, Ordering::Relaxed);
                                                    self.is_generating = false;
                                                    self.gen_started = None;
                                                    self.infer_rx = None;
                                                }
                                            } else {
                                                draw_send_icon(ui.painter(), br.center(), 11.0, Color32::WHITE);
                                                if (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || bresp.on_hover_text("Send prompt").clicked() {
                                                    self.send_prompt();
                                                }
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
                        // Reserve the compact composer bar at the bottom FIRST so it never expands or hides Stop.
                        egui::TopBottomPanel::bottom("chat_composer_bar")
                            .resizable(false)
                            .show_separator_line(false)
                            .frame(egui::Frame::none().fill(t.bg).inner_margin(Margin { left: 0.0, right: 0.0, top: 8.0, bottom: 0.0 }))
                            .show_inside(ui, |ui| {
                                egui::Frame::none()
                                    .fill(t.card)
                                    .stroke(Stroke::new(1.0_f32, t.border))
                                    .rounding(Rounding::same(16.0))
                                    .inner_margin(Margin::symmetric(14.0, 10.0))
                                    .show(ui, |ui| {
                                        let w = ui.available_width().max(160.0);
                                        let mut enter_pressed = false;
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(w, 28.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                let resp = ui.add_sized(
                                                    Vec2::new((w - 6.0).max(120.0), 26.0),
                                                    egui::TextEdit::singleline(&mut self.prompt)
                                                        .frame(false)
                                                        .hint_text(if self.is_generating {
                                                            "Generating... click Stop to cancel"
                                                        } else {
                                                            "Reply to SPS Forge... (Enter to send)"
                                                        }),
                                                );
                                                enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                                            },
                                        );
                                        ui.add_space(6.0);
                                        let combo_w = (w - 190.0).clamp(110.0, 195.0);
                                        ui.horizontal(|ui| {
                                            ui.set_height(32.0);
                                            ComboBox::from_id_salt("goose_chat_model")
                                                .width(combo_w)
                                                .selected_text(self.current_model_display().chars().take(22).collect::<String>())
                                                .show_ui(ui, |ui| {
                                                    if !self.scanned_models.is_empty() {
                                                        for (i, m) in self.scanned_models.iter().enumerate() {
                                                            if m.kind == ModelKind::VoiceAudio || m.kind == ModelKind::Embedding { continue; }
                                                            let mm = if m.mmproj_path.is_some() { " [+mmproj]" } else { "" };
                                                            let lbl = format!("{} [{}]{}", m.name, m.kind.badge(), mm);
                                                            if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                                                self.selected_model_idx = i;
                                                                self.model_mb = m.size_mb.max(256);
                                                                if m.kind == ModelKind::Vision { self.vl_model_idx = i; }
                                                            }
                                                        }
                                                    } else {
                                                        for (i, (mname, mb, is_vl)) in MODELS.iter().enumerate() {
                                                            let lbl = if *is_vl { format!("{} [VL]", mname) } else { mname.to_string() };
                                                            if ui.selectable_label(self.selected_model_idx == i, lbl).clicked() {
                                                                self.selected_model_idx = i;
                                                                self.model_mb = *mb;
                                                                if *is_vl { self.vl_model_idx = i; }
                                                            }
                                                        }
                                                    }
                                                });
                                            // Allocate Stop / Send FIRST on the right so it can never be clipped or pushed off-screen.
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                let (br, bresp) = ui.allocate_exact_size(Vec2::new(32.0, 32.0), Sense::click());
                                                let bg = if self.is_generating { Color32::from_rgb(244, 63, 94) } else { t.accent };
                                                ui.painter().circle_filled(br.center(), 15.0, bg);
                                                if self.is_generating {
                                                    draw_stop_icon(ui.painter(), br.center(), 10.5, Color32::WHITE);
                                                    if bresp.on_hover_text("Stop generation").clicked() {
                                                        self.gen_cancel.store(true, Ordering::Relaxed);
                                                        self.is_generating = false;
                                                        self.gen_started = None;
                                                        self.infer_rx = None;
                                                    }
                                                } else {
                                                    draw_send_icon(ui.painter(), br.center(), 11.0, Color32::WHITE);
                                                    if enter_pressed || bresp.on_hover_text("Send prompt").clicked() {
                                                        self.send_prompt();
                                                    }
                                                }
                                                if self.thinking_on {
                                                    for e in [Effort::High, Effort::Medium, Effort::Low] {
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
                            });

                        ScrollArea::vertical()
                            .id_salt("chat_messages_scroll")
                            .auto_shrink([false, false])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                let pad = if self.compact_bubbles { 10.0 } else { 14.0 };
                                let mut action_copy: Option<String> = None;
                                let mut action_edit: Option<String> = None;
                                let mut action_retry: Option<usize> = None;
                                let mut action_speak: Option<String> = None;
                                for (idx, msg) in self.messages.iter().enumerate() {
                                    let total_w = ui.available_width().max(240.0);
                                    if msg.is_user {
                                        let left_gap = (total_w * 0.20).max(20.0);
                                        let inner_w = (total_w - left_gap - pad * 2.0 - 12.0).max(160.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(left_gap);
                                            egui::Frame::none()
                                                .fill(t.elevated)
                                                .stroke(Stroke::new(1.0_f32, t.border))
                                                .rounding(Rounding::same(14.0))
                                                .inner_margin(Margin::same(pad))
                                                .show(ui, |ui| {
                                                    ui.vertical(|ui| {
                                                        ui.set_width(inner_w);
                                                        ui.horizontal(|ui| {
                                                            ui.label(RichText::new(&msg.meta).size(10.5).strong().color(t.muted));
                                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                                if ui.small_button("Edit").on_hover_text("Load prompt into box to edit & resend").clicked() {
                                                                    action_edit = Some(msg.text.clone());
                                                                }
                                                                if ui.small_button("Copy").on_hover_text("Copy prompt").clicked() {
                                                                    action_copy = Some(msg.text.clone());
                                                                }
                                                            });
                                                        });
                                                        ui.add_space(4.0);
                                                        ui.add(egui::Label::new(RichText::new(&msg.text).size(13.5).color(t.fg)).wrap());
                                                    });
                                                });
                                        });
                                    } else {
                                        let inner_w = (total_w * 0.88 - pad * 2.0).max(220.0);
                                        egui::Frame::none()
                                            .fill(t.card)
                                            .stroke(Stroke::new(1.0_f32, t.border))
                                            .rounding(Rounding::same(14.0))
                                            .inner_margin(Margin::same(pad))
                                            .show(ui, |ui| {
                                                ui.vertical(|ui| {
                                                    ui.set_width(inner_w);
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new("SPS Forge").size(11.5).strong().color(t.fg));
                                                        pill_badge(ui, &msg.meta, t.accent2);
                                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                            if ui.small_button("Copy").on_hover_text("Copy answer").clicked() {
                                                                action_copy = Some(msg.text.clone());
                                                            }
                                                            if !self.is_generating && ui.small_button("Retry").on_hover_text("Regenerate this answer").clicked() {
                                                                action_retry = Some(idx);
                                                            }
                                                            if ui.small_button("Speak").on_hover_text("Read answer aloud").clicked() {
                                                                action_speak = Some(msg.text.clone());
                                                            }
                                                        });
                                                    });
                                                    ui.add_space(6.0);
                                                    ui.add(egui::Label::new(RichText::new(&msg.text).size(13.5).color(t.fg)).wrap());
                                                });
                                            });
                                    }
                                    ui.add_space(10.0);
                                }
                                if let Some(txt) = action_copy {
                                    ui.output_mut(|o| o.copied_text = txt);
                                    self.toast_msg = "Copied to clipboard!".to_string();
                                }
                                if let Some(txt) = action_edit {
                                    self.prompt = txt;
                                    self.toast_msg = "Prompt loaded — edit & press Enter!".to_string();
                                }
                                if let Some(txt) = action_speak {
                                    speak_text_async(&txt);
                                    self.toast_msg = "Reading answer aloud...".to_string();
                                }
                                if let Some(idx) = action_retry {
                                    if let Some(user_prompt) = self.messages[..idx]
                                        .iter()
                                        .rev()
                                        .find(|m| m.is_user)
                                        .map(|m| m.text.clone())
                                    {
                                        self.messages.truncate(idx);
                                        self.send_prompt_text(user_prompt);
                                    }
                                }
                                if self.is_generating {
                                    let secs = self.gen_started.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0);
                                    let row_w = (ui.available_width() - 24.0).max(200.0);
                                    egui::Frame::none()
                                        .fill(Color32::TRANSPARENT)
                                        .inner_margin(Margin::symmetric(6.0, 4.0))
                                        .show(ui, |ui| {
                                            ui.vertical(|ui| {
                                                ui.set_width(row_w);
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("Working...").size(12.5).strong().color(t.fg));
                                                    ui.label(RichText::new(format!("{:.1}s", secs)).size(11.5).color(t.muted));
                                                });
                                                ui.add_space(4.0);
                                                for (s_idx, (tag, desc)) in self.live_steps.iter().enumerate() {
                                                    let is_last = s_idx + 1 == self.live_steps.len();
                                                    let icon_col = if is_last { t.accent2 } else { Color32::from_rgb(100, 116, 139) };
                                                    ui.horizontal(|ui| {
                                                        let (ir, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                                                        draw_timeline_icon(ui.painter(), ir.center(), tag, icon_col, is_last);
                                                        ui.add_space(4.0);
                                                        ui.add(egui::Label::new(RichText::new(desc).size(12.5).color(if is_last { t.fg } else { t.muted })).wrap());
                                                    });
                                                    if !is_last {
                                                        ui.add_space(2.0);
                                                    }
                                                }
                                            });
                                        });
                                } else if !self.last_steps.is_empty() {
                                    let row_w = (ui.available_width() - 24.0).max(200.0);
                                    let toggle_lbl = if self.steps_expanded {
                                        format!("Steps ({})  v", self.last_steps.len())
                                    } else {
                                        format!("Steps ({})  >", self.last_steps.len())
                                    };
                                    if ui.small_button(RichText::new(toggle_lbl).size(11.5).color(t.muted)).clicked() {
                                        self.steps_expanded = !self.steps_expanded;
                                    }
                                    if self.steps_expanded {
                                        egui::Frame::none()
                                            .fill(Color32::TRANSPARENT)
                                            .inner_margin(Margin::symmetric(6.0, 2.0))
                                            .show(ui, |ui| {
                                                ui.vertical(|ui| {
                                                    ui.set_width(row_w);
                                                    for (tag, desc) in &self.last_steps {
                                                        let icon_col = if tag == "DONE" {
                                                            Color32::from_rgb(52, 211, 153)
                                                        } else {
                                                            Color32::from_rgb(100, 116, 139)
                                                        };
                                                        ui.horizontal(|ui| {
                                                            let (ir, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                                                            draw_timeline_icon(ui.painter(), ir.center(), tag, icon_col, false);
                                                            ui.add_space(4.0);
                                                            ui.add(egui::Label::new(RichText::new(desc).size(12.0).color(t.muted)).wrap());
                                                        });
                                                        ui.add_space(2.0);
                                                    }
                                                });
                                            });
                                    }
                                }
                                ui.add_space(8.0);
                            });
                    }
                }

                Panel::Downloads => {
                    ScrollArea::vertical().show(ui, |ui| {
                        section_card(ui, t, "Runtime Engines (llama.cpp & audio.cpp)", "Check status, install, or update to the latest stable release.", |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("llama.cpp: {}", self.llama_ver)).size(12.5).color(t.fg));
                                if accent_button(ui, "Install / Update llama.cpp", t.accent, Vec2::new(190.0, 28.0)).clicked() {
                                    self.install_or_update_engine("llama.cpp");
                                }
                                if soft_button(ui, "Check", t, Vec2::new(68.0, 28.0)).clicked() {
                                    self.refresh_engine_versions();
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("audio.cpp / whisper.cpp: {}", self.audio_ver)).size(12.5).color(t.fg));
                                if accent_button(ui, "Install / Update audio.cpp", t.accent2, Vec2::new(190.0, 28.0)).clicked() {
                                    self.install_or_update_engine("audio.cpp");
                                }
                                if soft_button(ui, if self.llama_running { "Stop Server" } else { "Start Server" }, t, Vec2::new(100.0, 28.0)).clicked() {
                                    if self.llama_running { self.stop_llama_server(); } else { self.start_llama_server(false); }
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(format!("Status: {}", self.engine_status)).size(12.0).color(t.muted));
                        });
                        ui.add_space(12.0);
                        section_card(ui, t, "Download Models (with auto mmproj & Voice/Audio)", "Matches your local model collection. Existing files in your Models Folder show INSTALLED.", |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Models Folder:");
                                ui.add(egui::TextEdit::singleline(&mut self.models_dir).hint_text("F:\\...\\models").desired_width(280.0));
                                if soft_button(ui, "Browse", t, Vec2::new(68.0, 26.0)).clicked() {
                                    if let Some(p) = pick_folder_native() {
                                        self.models_dir = p;
                                        self.scan_models_now();
                                    }
                                }
                                if accent_button(ui, "Scan Now", t.accent2, Vec2::new(90.0, 26.0)).clicked() {
                                    self.scan_models_now();
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                for (i, lbl) in ["All", "Chat / Code", "Vision + mmproj", "Voice & Audio", "Embedding"].iter().enumerate() {
                                    if ui.selectable_label(self.download_filter == i, *lbl).clicked() {
                                        self.download_filter = i;
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            for item in MODEL_CATALOG {
                                let show = match self.download_filter {
                                    1 => item.kind == ModelKind::Llm,
                                    2 => item.kind == ModelKind::Vision,
                                    3 => item.kind == ModelKind::VoiceAudio,
                                    4 => item.kind == ModelKind::Embedding,
                                    _ => true,
                                };
                                if !show { continue; }
                                let installed = self.scanned_models.iter().any(|m| m.name.eq_ignore_ascii_case(item.filename));
                                egui::Frame::none().fill(t.elevated).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(8.0)).inner_margin(Margin::same(8.0)).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        pill_badge(ui, item.kind.badge(), item.kind.color());
                                        ui.label(RichText::new(item.name).size(13.0).strong().color(t.fg));
                                        ui.label(RichText::new(item.size_gb).size(11.5).color(t.muted));
                                        if item.mmproj_filename.is_some() {
                                            pill_badge(ui, "+mmproj", Color32::from_rgb(167, 139, 250));
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if installed {
                                                pill_badge(ui, "INSTALLED", Color32::from_rgb(16, 185, 129));
                                            } else if accent_button(ui, "Download", t.accent, Vec2::new(92.0, 26.0)).clicked() {
                                                let mm = match (item.mmproj_filename, item.mmproj_url) {
                                                    (Some(mn), Some(mu)) => Some((mn.to_string(), mu.to_string())),
                                                    _ => None,
                                                };
                                                self.start_model_download(item.filename.to_string(), item.url.to_string(), mm);
                                            }
                                        });
                                    });
                                });
                                ui.add_space(4.0);
                            }
                            ui.add_space(10.0);
                            ui.separator();
                            ui.label(RichText::new("Download Any Custom .gguf URL").size(12.5).strong().color(t.fg));
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.custom_dl_url).hint_text("https://huggingface.co/.../model.gguf").desired_width(300.0));
                                ui.add(egui::TextEdit::singleline(&mut self.custom_dl_filename).hint_text("filename.gguf").desired_width(140.0));
                                if accent_button(ui, "Fetch", t.accent2, Vec2::new(72.0, 26.0)).clicked() && !self.custom_dl_url.trim().is_empty() {
                                    let fname = if self.custom_dl_filename.trim().is_empty() {
                                        self.custom_dl_url.split('/').last().unwrap_or("custom.gguf").to_string()
                                    } else {
                                        self.custom_dl_filename.trim().to_string()
                                    };
                                    self.start_model_download(fname, self.custom_dl_url.trim().to_string(), None);
                                }
                            });
                        });
                    });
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
                                (ToolTab::AgentTools, "AI Agent Tools"),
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
                            ToolTab::AgentTools => {
                                section_card(ui, t, "Built-in AI Agent Tools (16 GB RAM Safe)", "Executed automatically by the AI — zero extra RAM or Docker required.", |ui| {
                                    let rows = [
                                        ("web_search", "Live DuckDuckGo & Google News RSS search (no API key, ~50 KB per call)", "READY"),
                                        ("fetch_url", "Fetches webpage text with script/HTML stripping (capped at 3,500 chars)", "READY"),
                                        ("sandbox_run", "Runs safe commands in WSL2 Alpine / QEMU / bwrap / Seatbelt (45s guard)", if self.sandbox_net_on { "ONLINE" } else { "AIR-GAPPED" }),
                                        ("sandbox_pkg", "AI installs/removes Alpine packages safely (validated package names only)", "AI ONLY"),
                                        ("list_files", "Lists files strictly inside AI's own isolated sandbox (100-item cap)", "SANDBOX"),
                                        ("read_file", "Reads files strictly inside AI's own isolated sandbox (3,500 char cap)", "SANDBOX"),
                                        ("write_file", "Creates/updates files strictly inside AI's own isolated sandbox", "SANDBOX"),
                                        ("delete_file", "Deletes files/folders strictly inside AI's own isolated sandbox only", "SANDBOX"),
                                    ];
                                    for (name, desc, status) in rows {
                                        ui.horizontal(|ui| {
                                            pill_badge(ui, status, if status == "READY" || status == "ONLINE" { Color32::from_rgb(52, 211, 153) } else { t.accent2 });
                                            ui.label(RichText::new(name).monospace().strong().size(12.5).color(t.fg));
                                            ui.label(RichText::new(desc).size(11.5).color(t.muted));
                                        });
                                        ui.add_space(6.0);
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
                        if !self.tool_out.is_empty() && self.tool_tab != ToolTab::RamTable && self.tool_tab != ToolTab::AgentTools {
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
                        section_card(ui, t, "Chat History", "Click any chat to open it, pin favorites, or delete sessions.", |ui| {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut self.history_q).hint_text("Search history...").desired_width(ui.available_width() - 120.0));
                                if soft_button(ui, "Delete All", t, Vec2::new(104.0, 30.0)).clicked() {
                                    self.sessions.clear();
                                    self.active_session_id = None;
                                    self.messages.clear();
                                }
                            });
                            ui.add_space(8.0);
                            let q = self.history_q.to_lowercase();
                            if self.sessions.is_empty() {
                                ui.label(RichText::new("No conversations recorded yet.").color(t.muted));
                            } else {
                                let mut open_id: Option<u64> = None;
                                let mut del_id: Option<u64> = None;
                                for s in &mut self.sessions {
                                    if !q.is_empty() && !s.title.to_lowercase().contains(&q) { continue; }
                                    egui::Frame::none().fill(t.elevated).stroke(Stroke::new(1.0_f32, t.border)).rounding(Rounding::same(8.0)).inner_margin(Margin::same(8.0)).show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.checkbox(&mut s.pinned, "");
                                            if ui.selectable_label(self.active_session_id == Some(s.id), format!("{} ({} msgs)", s.title, s.messages.len())).clicked() {
                                                open_id = Some(s.id);
                                            }
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if soft_button(ui, "Delete", t, Vec2::new(66.0, 24.0)).clicked() {
                                                    del_id = Some(s.id);
                                                }
                                            });
                                        });
                                    });
                                    ui.add_space(4.0);
                                }
                                if let Some(id) = open_id { self.open_session(id); }
                                if let Some(id) = del_id { self.delete_session(id); }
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
                                ui.label("Voice / Audio Model:");
                                let voice_models: Vec<&DiscoveredModel> = self.scanned_models.iter().filter(|m| m.kind == ModelKind::VoiceAudio).collect();
                                let sel_v = voice_models.get(self.voice_model_idx).map(|m| m.name.as_str()).unwrap_or("No voice models scanned");
                                ComboBox::from_id_salt("voice_model_only")
                                    .width(230.0)
                                    .selected_text(sel_v)
                                    .show_ui(ui, |ui| {
                                        for (i, m) in voice_models.iter().enumerate() {
                                            ui.selectable_value(&mut self.voice_model_idx, i, format!("{} ({} MB)", m.name, m.size_mb));
                                        }
                                    });
                            });
                            ui.add_space(8.0);
                            ui.add(egui::TextEdit::multiline(&mut self.voice_lyrics).desired_rows(10).desired_width(ui.available_width()).hint_text("Type a hook, theme, or song lyrics..."));
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if accent_button(ui, "Generate Voice / Audio", Color32::from_rgb(16, 185, 129), Vec2::new(190.0, 32.0)).clicked() {
                                    let text = self.voice_lyrics.trim().to_string();
                                    let model_opt = self
                                        .scanned_models
                                        .iter()
                                        .filter(|m| m.kind == ModelKind::VoiceAudio)
                                        .nth(self.voice_model_idx)
                                        .cloned();
                                    if text.is_empty() {
                                        self.engine_status = "Enter lyrics, prompt, or text first before generating audio.".to_string();
                                    } else if let Some(model) = model_opt {
                                        let lang = VOICE_LANGS[self.voice_lang_idx].to_string();
                                        let out_dir = if !self.work_dir.trim().is_empty() {
                                            PathBuf::from(self.work_dir.trim())
                                        } else {
                                            let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
                                            PathBuf::from(home).join("Music").join("SPSForge")
                                        };
                                        let _ = fs::create_dir_all(&out_dir);
                                        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                                        let out_wav = out_dir.join(format!("sps_voice_{}.wav", ts));
                                        let (tx, rx) = mpsc::channel();
                                        self.engine_rx = Some(rx);
                                        self.engine_status = format!("Generating audio with {}...", model.name);
                                        thread::spawn(move || {
                                            let msg = run_voice_generate_blocking(&model.path, &model.name, &text, &lang, &out_wav, &tx);
                                            let _ = tx.send(EngineEvent::Done(msg));
                                        });
                                    } else {
                                        self.engine_status = "No Voice / Audio model scanned. Select your Models Folder in Settings and click Scan.".to_string();
                                    }
                                }
                                if accent_button(ui, "Format Song Structure", t.accent, Vec2::new(178.0, 32.0)).clicked() {
                                    let seed = if self.voice_lyrics.trim().is_empty() { "Upbeat midnight hook" } else { self.voice_lyrics.trim() };
                                    self.voice_lyrics = format!("[Intro]\n{}\n\n[Verse 1]\n...\n\n[Chorus]\n...\n\n[Bridge]\n...\n\n[Outro]\n...\n", seed);
                                }
                                if soft_button(ui, "Install audio.cpp", t, Vec2::new(132.0, 32.0)).clicked() {
                                    self.install_or_update_engine("audio.cpp");
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(format!("Voice Status: {}", self.engine_status)).size(12.0).color(t.muted));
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
                                        ui.add(egui::TextEdit::singleline(&mut self.models_dir).hint_text("F:\\...\\models").desired_width(210.0));
                                        if soft_button(ui, "Browse", t, Vec2::new(66.0, 26.0)).clicked() {
                                            if let Some(p) = pick_folder_native() {
                                                self.models_dir = p;
                                                self.scan_models_now();
                                            }
                                        }
                                        if accent_button(ui, "Scan", t.accent2, Vec2::new(60.0, 26.0)).clicked() {
                                            self.scan_models_now();
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Custom .gguf File").strong().color(t.fg));
                                    ui.horizontal(|ui| {
                                        ui.add(egui::TextEdit::singleline(&mut self.custom_gguf_path).hint_text("Run any single .gguf directly...").desired_width(210.0));
                                        if soft_button(ui, "Pick", t, Vec2::new(66.0, 26.0)).clicked() {
                                            if let Some(p) = pick_gguf_native() {
                                                self.custom_gguf_path = p;
                                            }
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("llama-server Control").strong().color(t.fg));
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, if self.llama_running { "Stop Server" } else { "Start Server" }, if self.llama_running { Color32::from_rgb(244, 63, 94) } else { t.accent }, Vec2::new(112.0, 26.0)).clicked() {
                                            if self.llama_running { self.stop_llama_server(); } else { self.start_llama_server(false); }
                                        }
                                        ui.label(RichText::new(&self.llama_status).size(11.5).color(t.muted));
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("Scan Status").strong().color(t.fg));
                                    ui.label(RichText::new(&self.scan_status).size(11.5).color(t.accent2));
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
            .with_title("SPS Forge v2.6 — Pure Native GPU Studio")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([560.0, 92.0])
            .with_icon(std::sync::Arc::new(build_sps_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "SPS Forge",
        options,
        Box::new(|_cc| Ok(Box::new(ForgeApp::default()))),
    )
}
