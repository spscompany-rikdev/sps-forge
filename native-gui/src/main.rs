#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! SPS Forge v1.6 — 100% Pure Native GPU Desktop Application (Rust eframe/egui).
//! ZERO WebView, ZERO Chromium, ZERO Electron, ZERO browser connection.
//! Links directly against `sps_forge_core` for security policy & OOM watchdog math.

use eframe::egui::{self, Color32, Rounding, Key, Modifiers, Pos2, RichText, Stroke, Vec2, ViewportCommand};
use sps_forge_core::{classify_command, oom_watchdog, os_sandbox_backend, recommend_safe_ctx, CommandDecision, OomStatus, PermissionMode};
use std::time::{SystemTime, UNIX_EPOCH};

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
}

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
    Sandbox,
    Tools,
    Extensions,
    Skills,
    History,
    Voice,
    Themes,
    Shortcuts,
    Settings,
}

#[derive(Clone, Copy)]
struct ThemePack {
    name: &'static str,
    dark: bool,
    bg: Color32,
    surface: Color32,
    card: Color32,
    accent: Color32,
    fg: Color32,
}

const THEMES: &[ThemePack] = &[
    ThemePack { name: "Forge Ember", dark: true, bg: Color32::from_rgb(13, 16, 23), surface: Color32::from_rgb(20, 25, 37), card: Color32::from_rgb(25, 32, 48), accent: Color32::from_rgb(255, 107, 53), fg: Color32::from_rgb(238, 242, 249) },
    ThemePack { name: "Arctic Light", dark: false, bg: Color32::from_rgb(244, 247, 251), surface: Color32::from_rgb(255, 255, 255), card: Color32::from_rgb(240, 244, 250), accent: Color32::from_rgb(37, 99, 235), fg: Color32::from_rgb(22, 32, 50) },
    ThemePack { name: "Midnight Cobalt", dark: true, bg: Color32::from_rgb(8, 14, 28), surface: Color32::from_rgb(14, 23, 42), card: Color32::from_rgb(20, 32, 56), accent: Color32::from_rgb(6, 182, 212), fg: Color32::from_rgb(232, 241, 255) },
    ThemePack { name: "Emerald Matrix", dark: true, bg: Color32::from_rgb(7, 17, 14), surface: Color32::from_rgb(13, 27, 23), card: Color32::from_rgb(18, 37, 31), accent: Color32::from_rgb(16, 185, 129), fg: Color32::from_rgb(230, 247, 241) },
    ThemePack { name: "Cyber Violet", dark: true, bg: Color32::from_rgb(16, 10, 26), surface: Color32::from_rgb(24, 16, 40), card: Color32::from_rgb(33, 22, 54), accent: Color32::from_rgb(168, 85, 247), fg: Color32::from_rgb(243, 235, 255) },
    ThemePack { name: "Solar Amber", dark: true, bg: Color32::from_rgb(18, 15, 11), surface: Color32::from_rgb(27, 22, 16), card: Color32::from_rgb(36, 29, 21), accent: Color32::from_rgb(245, 158, 11), fg: Color32::from_rgb(249, 242, 231) },
    ThemePack { name: "Rose Quartz", dark: true, bg: Color32::from_rgb(21, 12, 18), surface: Color32::from_rgb(31, 18, 26), card: Color32::from_rgb(41, 24, 35), accent: Color32::from_rgb(244, 63, 94), fg: Color32::from_rgb(251, 239, 245) },
    ThemePack { name: "Nordic Slate", dark: true, bg: Color32::from_rgb(30, 36, 46), surface: Color32::from_rgb(37, 44, 56), card: Color32::from_rgb(44, 52, 66), accent: Color32::from_rgb(136, 192, 208), fg: Color32::from_rgb(229, 233, 240) },
    ThemePack { name: "Paper Sepia", dark: false, bg: Color32::from_rgb(246, 240, 228), surface: Color32::from_rgb(252, 248, 240), card: Color32::from_rgb(237, 228, 211), accent: Color32::from_rgb(194, 65, 12), fg: Color32::from_rgb(43, 36, 28) },
    ThemePack { name: "Monochrome Pro", dark: true, bg: Color32::from_rgb(10, 10, 10), surface: Color32::from_rgb(19, 19, 19), card: Color32::from_rgb(27, 27, 27), accent: Color32::from_rgb(229, 229, 229), fg: Color32::from_rgb(245, 245, 245) },
];

struct ForgeApp {
    stage: u8, // 0 = profile picker, 1 = mode picker, 2 = workspace
    profiles: Vec<String>,
    new_profile: String,
    active_profile: String,

    mode: AppMode,
    panel: Panel,
    perm_mode: PermissionMode,

    thinking_on: bool,
    effort: Effort,

    sandbox_net_on: bool,
    sandbox_sidebar: bool,
    sandbox_logs: Vec<String>,

    do_live_task: String,
    do_live_status: String,

    prompt: String,
    messages: Vec<(bool, String)>, // (is_user, text)
    history: Vec<(String, bool)>,  // (title, pinned)
    history_q: String,

    exts: Vec<(&'static str, &'static str, bool)>,
    skills: Vec<(&'static str, &'static str)>,

    voice_lyrics: String,
    backend_name: String,
    server_url: String,
    models_dir: String,
    model_mb: u64,
    ctx_tokens: u64,
    avail_ram_mb: u64,
    oom_report: String,
    oom_blocked: bool,
    recommended_ctx: u64,
    reserve_mb: u64,
    auto_safe_ctx: bool,
    temperature: f32,
    top_p: f32,
    max_tokens: u32,
    gpu_layers: u32,
    cpu_threads: u32,

    tool_text: String,
    tool_out: String,

    theme_idx: usize,
    glow_cursor: bool,
    cursor_ring: Pos2,
    toast_msg: String,
}

impl Default for ForgeApp {
    fn default() -> Self {
        Self {
            stage: 0,
            profiles: vec!["Default".to_string(), "Coding".to_string()],
            new_profile: String::new(),
            active_profile: "Default".to_string(),
            mode: AppMode::Chat,
            panel: Panel::Chat,
            perm_mode: PermissionMode::SafeAuto,
            thinking_on: true,
            effort: Effort::Medium,
            sandbox_net_on: false,
            sandbox_sidebar: true,
            sandbox_logs: vec![
                "[boot] Native GPU SPS Forge v1.6 ready (ZERO WebView / ZERO browser).".to_string(),
                format!("[sandbox] Backend: {} | Internet: OFF (air-gapped).", os_sandbox_backend()),
            ],
            do_live_task: String::new(),
            do_live_status: "Ready · Actions: left/right/double click, scroll, type · Esc to stop".to_string(),
            prompt: String::new(),
            messages: Vec::new(),
            history: Vec::new(),
            history_q: String::new(),
            exts: vec![
                ("Linux Sandbox Runner", "AI-only isolated execution with Zig+Rust guards", true),
                ("File Creator", "Generates downloadable outputs; zero auto-touch host files", true),
                ("Web Search", "Public documentation lookup (respects net toggle)", true),
                ("audio.cpp / whisper.cpp", "Optional voice & lyrics engine", false),
                ("Do Live VL Bridge", "Native mouse/keyboard control with Esc emergency stop", true),
                ("Calculator & Unit Engine", "Exact math, RAM MB/GB & token estimation", true),
                ("SHA-256 & File Verifier", "Verify downloads and updates with zero host exposure", true),
                ("Diff & Patch Reviewer", "Inspect code edits cleanly before accepting", true),
                ("Context Compactor", "Shrinks long chats to prevent OOM on 16 GB PCs", true),
                ("Local VL Screenshot Reader", "Feeds screen captures to VL model in Do Live", false),
            ],
            skills: vec![
                ("coder", "Clean, verified edits in Rust, Zig, C++"),
                ("voice_lyrics", "Multilingual English/Hindi/Bengali song lyrics"),
                ("security_audit", "Command, path, and update safety checks"),
                ("desktop_automation", "Safe Do Live VL click & typing rules"),
                ("prompt_architect", "High-signal structured prompts"),
                ("research_synthesizer", "Grounded multi-source summaries"),
                ("data_analyst", "Safe CSV/JSON analysis on uploaded files"),
            ],
            voice_lyrics: String::new(),
            backend_name: "llama.cpp".to_string(),
            server_url: "http://127.0.0.1:8080/v1".to_string(),
            models_dir: String::new(),
            model_mb: 4400,
            ctx_tokens: 4096,
            avail_ram_mb: 10240,
            oom_report: "Click Run Watchdog Check to verify RAM headroom.".to_string(),
            oom_blocked: false,
            recommended_ctx: 4096,
            reserve_mb: 1536,
            auto_safe_ctx: false,
            temperature: 0.7,
            top_p: 0.9,
            max_tokens: 2048,
            gpu_layers: 20,
            cpu_threads: 6,
            tool_text: String::new(),
            tool_out: String::new(),
            theme_idx: 0,
            glow_cursor: true,
            cursor_ring: Pos2::new(-100.0, -100.0),
            toast_msg: String::new(),
        }
    }
}

impl ForgeApp {
    fn apply_theme(&self, ctx: &egui::Context) {
        let t = THEMES[self.theme_idx];
        let mut vis = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        vis.panel_fill = t.surface;
        vis.window_fill = t.card;
        vis.widgets.inactive.bg_fill = t.card;
        vis.widgets.hovered.bg_fill = t.card;
        vis.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, t.accent);
        vis.selection.bg_fill = t.accent;
        vis.override_text_color = Some(t.fg);
        ctx.set_visuals(vis);
    }

    fn enter_do_live(&mut self, ctx: &egui::Context) {
        self.mode = AppMode::DoLive;
        ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(760.0, 148.0)));
        self.do_live_status = "Floating native bar active · Press Esc or switch mode to restore".to_string();
    }

    fn exit_do_live(&mut self, ctx: &egui::Context, next_mode: AppMode) {
        self.mode = next_mode;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(1280.0, 820.0)));
        self.toast_msg = format!("Do Live stopped. Switched to {}.", next_mode.label());
    }

    fn send_prompt(&mut self) {
        let text = self.prompt.trim().to_string();
        if text.is_empty() {
            return;
        }
        let status = oom_watchdog(self.avail_ram_mb, self.model_mb, self.ctx_tokens, self.reserve_mb);
        if status == OomStatus::Block {
            let rec = recommend_safe_ctx(self.avail_ram_mb, self.model_mb, self.reserve_mb);
            let warn = if rec > 0 {
                format!("Model stopped by OOM Watchdog! Context {} exceeds available RAM ({} MB). Open Settings and set ctx to {} tokens.", self.ctx_tokens, self.avail_ram_mb, rec)
            } else {
                format!("Model stopped by OOM Watchdog! Model ({} MB) exceeds available RAM ({} MB). Choose a smaller model.", self.model_mb, self.avail_ram_mb)
            };
            self.toast_msg = warn.clone();
            self.messages.push((false, warn));
            return;
        }
        self.prompt.clear();
        self.messages.push((true, text.clone()));
        self.history.insert(0, (text.chars().take(48).collect(), false));

        if text.to_lowercase().contains("rm -rf") || text.to_lowercase().contains("sudo ") {
            let dec = classify_command(&text, self.perm_mode);
            if dec == CommandDecision::Block {
                let msg = "Blocked by Rust security core: destructive or privileged command refused.";
                self.sandbox_logs.insert(0, format!("[BLOCKED] {}", text));
                self.messages.push((false, msg.to_string()));
                self.toast_msg = msg.to_string();
                return;
            }
        }

        let reply = if self.thinking_on {
            format!(
                "[Thinking: {} ({} tok budget) | {}]\nProcessed under {} mode (backend: {}, internet: {}).",
                self.effort.label(),
                self.effort.budget(),
                self.mode.label(),
                match self.perm_mode {
                    PermissionMode::Manual => "Manual",
                    PermissionMode::SafeAuto => "Safe Auto",
                    PermissionMode::FullAuto => "Full Auto",
                },
                self.backend_name,
                if self.sandbox_net_on { "ON" } else { "OFF" }
            )
        } else {
            format!(
                "[Fast Mode | Thinking OFF | {}]\nReady on backend {} ({}).",
                self.mode.label(),
                self.backend_name,
                self.server_url
            )
        };
        self.messages.push((false, reply));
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
            } else if mod_key && i.modifiers.shift && i.key_pressed(Key::L) {
                self.enter_do_live(ctx);
            } else if mod_key && i.modifiers.shift && i.key_pressed(Key::T) {
                self.panel = Panel::Themes;
            } else if i.key_pressed(Key::Escape) && self.mode == AppMode::DoLive {
                self.exit_do_live(ctx, AppMode::Chat);
            }
            let _ = Modifiers::NONE;
        });
    }

    fn draw_glow_cursor(&mut self, ctx: &egui::Context) {
        if !self.glow_cursor {
            return;
        }
        let accent = THEMES[self.theme_idx].accent;
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            if self.cursor_ring.x < 0.0 {
                self.cursor_ring = pos;
            } else {
                self.cursor_ring.x += (pos.x - self.cursor_ring.x) * 0.25;
                self.cursor_ring.y += (pos.y - self.cursor_ring.y) * 0.25;
            }
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("forge_cursor")));
            painter.circle_stroke(self.cursor_ring, 16.0, Stroke::new(1.8_f32, accent));
            painter.circle_filled(self.cursor_ring, 16.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26));
            painter.circle_filled(pos, 3.8, Color32::WHITE);
            ctx.request_repaint();
        }
    }
}

impl eframe::App for ForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.handle_shortcuts(ctx);
        let accent = THEMES[self.theme_idx].accent;

        // Floating Do Live Native OS Window (no main window visible)
        if self.stage == 2 && self.mode == AppMode::DoLive {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(accent, RichText::new("● DO LIVE").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Show Window").clicked() {
                            self.exit_do_live(ctx, AppMode::Chat);
                        }
                        for m in [AppMode::Chat, AppMode::Agent, AppMode::Think, AppMode::Voice] {
                            if ui.small_button(m.label()).clicked() {
                                self.exit_do_live(ctx, m);
                            }
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.do_live_task).hint_text("Speak or type custom task for VL model (click, right-click, type)...").desired_width(ui.available_width() - 90.0));
                    if ui.button("Run Task").clicked() && !self.do_live_task.trim().is_empty() {
                        self.do_live_status = format!("Dispatched VL task: {}", self.do_live_task.trim());
                    }
                });
                ui.label(RichText::new(&self.do_live_status).small());
            });
            self.draw_glow_cursor(ctx);
            return;
        }

        // Stage 0: Profile Picker
        if self.stage == 0 {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.heading(RichText::new("SPS FORGE").size(34.0).strong().color(accent));
                    ui.label("Pure Native GPU Desktop App · Zero WebView · Zero Browser");
                    ui.add_space(20.0);
                    ui.horizontal(|ui| {
                        for p in self.profiles.clone() {
                            if ui.add_sized([160.0, 68.0], egui::Button::new(RichText::new(&p).size(16.0).strong())).clicked() {
                                self.active_profile = p;
                                self.stage = 1;
                            }
                        }
                    });
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.new_profile).hint_text("New profile name"));
                        if ui.button("Create Profile").clicked() && !self.new_profile.trim().is_empty() {
                            self.profiles.push(self.new_profile.trim().to_string());
                            self.new_profile.clear();
                        }
                    });
                });
            });
            self.draw_glow_cursor(ctx);
            return;
        }

        // Stage 1: Mode Picker
        if self.stage == 1 {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(36.0);
                    ui.heading(RichText::new(format!("Welcome, {}", self.active_profile)).size(28.0).strong());
                    ui.label("Select a mode to launch SPS Forge");
                    ui.add_space(20.0);
                    ui.horizontal_wrapped(|ui| {
                        for &m in AppMode::all() {
                            if ui.add_sized([170.0, 74.0], egui::Button::new(RichText::new(m.label()).size(16.0).strong())).clicked() {
                                self.stage = 2;
                                if m == AppMode::DoLive {
                                    self.enter_do_live(ctx);
                                } else {
                                    self.mode = m;
                                    self.panel = if m == AppMode::Voice { Panel::Voice } else { Panel::Chat };
                                }
                            }
                        }
                    });
                });
            });
            self.draw_glow_cursor(ctx);
            return;
        }

        // Stage 2: Main Native Workspace
        egui::SidePanel::left("left_rail").default_width(210.0).show(ctx, |ui| {
            ui.heading(RichText::new("SPS FORGE").color(accent).strong());
            ui.label(RichText::new(format!("Profile: {}", self.active_profile)).small());
            ui.separator();
            if ui.button("+ New Session").clicked() {
                self.messages.clear();
                self.panel = Panel::Chat;
            }
            for (p, name) in [
                (Panel::Chat, "Workspace"),
                (Panel::Sandbox, "Linux Sandbox"),
                (Panel::Tools, "Tools"),
                (Panel::Extensions, "What AI Can Do"),
                (Panel::Skills, "Skills"),
                (Panel::History, "Chat History"),
                (Panel::Voice, "Voice & Lyrics"),
                (Panel::Themes, "Theme Store"),
                (Panel::Shortcuts, "Shortcuts"),
                (Panel::Settings, "Settings"),
            ] {
                if ui.selectable_label(self.panel == p, name).clicked() {
                    self.panel = p;
                }
            }
            ui.separator();
            ui.label("Permission Level");
            ui.radio_value(&mut self.perm_mode, PermissionMode::Manual, "Manual");
            ui.radio_value(&mut self.perm_mode, PermissionMode::SafeAuto, "Safe Auto");
            ui.radio_value(&mut self.perm_mode, PermissionMode::FullAuto, "Full Auto");
            ui.add_space(8.0);
            if ui.button("Switch Profile").clicked() {
                self.stage = 0;
            }
        });

        if self.sandbox_sidebar {
            egui::SidePanel::right("sb_sidebar").default_width(270.0).show(ctx, |ui| {
                ui.heading("Live Sandbox");
                ui.label(RichText::new(if self.sandbox_net_on { "Internet: ON" } else { "Internet: OFF (air-gapped)" }).color(if self.sandbox_net_on { Color32::GREEN } else { Color32::LIGHT_RED }));
                if ui.button(if self.sandbox_net_on { "Disable Internet" } else { "Enable Internet" }).clicked() {
                    self.sandbox_net_on = !self.sandbox_net_on;
                    self.sandbox_logs.insert(0, format!("[net] Internet manually set to {}", if self.sandbox_net_on { "ON" } else { "OFF" }));
                }
                ui.horizontal(|ui| {
                    if ui.button("Clear").clicked() {
                        self.sandbox_logs.clear();
                        self.sandbox_logs.push("[clear] Writable sandbox overlay wiped.".into());
                    }
                    if ui.button("1-Click Repair").clicked() {
                        self.sandbox_net_on = false;
                        self.sandbox_logs.clear();
                        self.sandbox_logs.push("[repair] Clean sandbox restored; internet locked OFF.".into());
                    }
                });
                ui.separator();
                ui.label(RichText::new("Read-only AI execution stream (no manual shell input).").small());
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for line in &self.sandbox_logs {
                        ui.label(RichText::new(line).monospace().small());
                    }
                });
            });
        }

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("mode_combo")
                    .selected_text(format!("Mode: {}", self.mode.label()))
                    .show_ui(ui, |ui| {
                        for &m in AppMode::all() {
                            if ui.selectable_label(self.mode == m, m.label()).clicked() {
                                if m == AppMode::DoLive {
                                    self.enter_do_live(ctx);
                                } else {
                                    self.mode = m;
                                }
                            }
                        }
                    });
                ui.separator();
                if ui.button(if self.sandbox_sidebar { "Hide Sandbox Log" } else { "Show Sandbox Log" }).clicked() {
                    self.sandbox_sidebar = !self.sandbox_sidebar;
                }
                if !self.toast_msg.is_empty() {
                    ui.separator();
                    ui.colored_label(accent, &self.toast_msg);
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| match self.panel {
            Panel::Chat => {
                egui::ScrollArea::vertical().max_height(ui.available_height() - 108.0).show(ui, |ui| {
                    if self.messages.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(48.0);
                            ui.heading(RichText::new("SPS FORGE").size(32.0).color(accent).strong());
                            ui.label("100% Native GPU Software · Zero WebView · Zero Browser");
                        });
                    }
                    for (is_u, txt) in &self.messages {
                        egui::Frame::none()
                            .fill(THEMES[self.theme_idx].card)
                            .rounding(Rounding::same(10.0))
                            .inner_margin(10.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(if *is_u { "You" } else { "SPS Forge" }).strong().color(accent));
                                ui.label(txt);
                            });
                        ui.add_space(6.0);
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.selectable_label(self.thinking_on, if self.thinking_on { "Thinking: ON" } else { "Thinking: OFF" }).clicked() {
                        self.thinking_on = !self.thinking_on;
                    }
                    if self.thinking_on {
                        for e in [Effort::Low, Effort::Medium, Effort::High] {
                            if ui.selectable_label(self.effort == e, e.label()).clicked() {
                                self.effort = e;
                            }
                        }
                        ui.label(RichText::new(format!("({} tok)", self.effort.budget())).small());
                    }
                });
                ui.horizontal(|ui| {
                    let resp = ui.add(egui::TextEdit::singleline(&mut self.prompt).hint_text("Ask SPS Forge...").desired_width(ui.available_width() - 78.0));
                    if (resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) || ui.button("Send").clicked() {
                        self.send_prompt();
                    }
                });
            }
            Panel::Sandbox => {
                ui.heading("Hardened Linux Sandbox");
                ui.label(format!("Backend: {}", os_sandbox_backend()));
                ui.label("Users cannot execute raw shell commands manually. Only the AI runs under your permission level.");
            }
            Panel::Tools => {
                ui.heading("Built-In Offline Tools");
                ui.text_edit_multiline(&mut self.tool_text);
                ui.horizontal(|ui| {
                    if ui.button("Count Words & Tokens").clicked() {
                        let w = self.tool_text.split_whitespace().count();
                        self.tool_out = format!("{} chars | {} words | ~{} tokens", self.tool_text.len(), w, (self.tool_text.len() + 3) / 4);
                    }
                    if ui.button("Generate Stamp ID").clicked() {
                        let ns = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
                        self.tool_out = format!("forge-{:x}", ns);
                    }
                });
                ui.label(RichText::new(&self.tool_out).monospace());
            }
            Panel::Extensions => {
                ui.heading("What AI Can Do (Extensions)");
                for (name, desc, on) in &mut self.exts {
                    ui.checkbox(on, format!("{} — {}", name, desc));
                }
            }
            Panel::Skills => {
                ui.heading("SPS Forge Skills");
                for (name, desc) in &self.skills {
                    ui.label(RichText::new(format!("• {} — {}", name, desc)));
                }
            }
            Panel::History => {
                ui.heading("Chat History");
                ui.text_edit_singleline(&mut self.history_q);
                if ui.button("Delete All").clicked() {
                    self.history.clear();
                }
                let q = self.history_q.to_lowercase();
                for (title, pinned) in &mut self.history {
                    if !q.is_empty() && !title.to_lowercase().contains(&q) {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        ui.checkbox(pinned, "");
                        ui.label(title.as_str());
                    });
                }
            }
            Panel::Voice => {
                ui.heading("Voice Commands & Lyrics Studio");
                ui.text_edit_multiline(&mut self.voice_lyrics);
                if ui.button("Format Song Structure").clicked() {
                    let seed = if self.voice_lyrics.trim().is_empty() { "Upbeat romantic hook" } else { self.voice_lyrics.trim() };
                    self.voice_lyrics = format!("[Intro]\n{}\n\n[Verse 1]\n...\n\n[Chorus]\n...\n", seed);
                }
            }
            Panel::Themes => {
                ui.heading("Interface Theme Store (10 Native GPU Themes)");
                ui.horizontal_wrapped(|ui| {
                    for (idx, t) in THEMES.iter().enumerate() {
                        let btn = egui::Button::new(RichText::new(t.name).color(t.fg)).fill(t.card).stroke(Stroke::new(2.0_f32, if self.theme_idx == idx { t.accent } else { t.surface }));
                        if ui.add_sized([180.0, 52.0], btn).clicked() {
                            self.theme_idx = idx;
                            self.toast_msg = format!("Theme applied: {}", t.name);
                        }
                    }
                });
                ui.checkbox(&mut self.glow_cursor, "Animated glowing GPU cursor");
            }
            Panel::Shortcuts => {
                ui.heading("Keyboard Shortcuts");
                for (k, d) in [
                    ("Ctrl + T", "Toggle Thinking ON / OFF"),
                    ("Ctrl + E", "Cycle Effort (Low -> Medium -> High)"),
                    ("Ctrl + B", "Toggle Live Sandbox sidebar"),
                    ("Ctrl + K", "Open Chat History"),
                    ("Ctrl + N", "New Session"),
                    ("Ctrl + Shift + L", "Enter Do Live floating bar"),
                    ("Ctrl + Shift + T", "Open Theme Store"),
                    ("Esc", "Emergency Stop Do Live"),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(k).monospace().strong().color(accent));
                        ui.label(d);
                    });
                }
            }
            Panel::Settings => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Settings, Engines & OOM Watchdog");
                    ui.horizontal(|ui| {
                        ui.label("Presets:");
                        if ui.button("Ultra-Light 8GB").clicked() { self.model_mb = 2400; self.ctx_tokens = 2048; self.max_tokens = 1024; self.gpu_layers = 8; }
                        if ui.button("Balanced 16GB").clicked() { self.model_mb = 4400; self.ctx_tokens = 4096; self.max_tokens = 2048; self.gpu_layers = 20; }
                        if ui.button("Max Quality 32GB").clicked() { self.model_mb = 8500; self.ctx_tokens = 16384; self.max_tokens = 4096; self.gpu_layers = 36; }
                    });
                    ui.separator();
                    ui.horizontal(|ui| { ui.label("Backend:"); ui.text_edit_singleline(&mut self.backend_name); });
                    ui.horizontal(|ui| { ui.label("Server URL:"); ui.text_edit_singleline(&mut self.server_url); });
                    ui.horizontal(|ui| { ui.label("Models Folder:"); ui.text_edit_singleline(&mut self.models_dir); });
                    ui.separator();
                    ui.add(egui::Slider::new(&mut self.avail_ram_mb, 2048..=65536).text("Available RAM (MB)"));
                    ui.add(egui::Slider::new(&mut self.reserve_mb, 512..=4096).text("OS Safety Reserve (MB)"));
                    ui.add(egui::Slider::new(&mut self.model_mb, 256..=32768).text("Model Size (MB)"));
                    ui.add(egui::Slider::new(&mut self.ctx_tokens, 512..=131072).text("Context Size (tokens)"));
                    ui.checkbox(&mut self.auto_safe_ctx, "Auto-snap context to safe position when RAM is low");

                    let status = oom_watchdog(self.avail_ram_mb, self.model_mb, self.ctx_tokens, self.reserve_mb);
                    let rec = recommend_safe_ctx(self.avail_ram_mb, self.model_mb, self.reserve_mb);
                    self.recommended_ctx = rec;
                    self.oom_blocked = status == OomStatus::Block;

                    if status == OomStatus::Block {
                        let msg = if rec > 0 {
                            format!("STOPPED: Context {} is too high for {} MB free RAM. Set ctx to {} tokens for the safe position.", self.ctx_tokens, self.avail_ram_mb, rec)
                        } else {
                            format!("STOPPED: Model ({} MB) is too large for {} MB free RAM. Pick a smaller quant.", self.model_mb, self.avail_ram_mb)
                        };
                        ui.colored_label(Color32::LIGHT_RED, RichText::new(&msg).strong());
                        if self.auto_safe_ctx && rec > 0 {
                            self.ctx_tokens = rec;
                            self.toast_msg = format!("Auto-adjusted ctx to safe value: {} tokens", rec);
                        } else if rec > 0 && ui.button(format!("Apply Safe Position ({} ctx)", rec)).clicked() {
                            self.ctx_tokens = rec;
                            self.oom_blocked = false;
                            self.toast_msg = format!("Context set to safe position: {} tokens", rec);
                        }
                    } else if status == OomStatus::Warning {
                        ui.colored_label(Color32::YELLOW, format!("WARNING: Tight RAM headroom. Recommended safe ctx: {} tokens.", rec));
                    } else {
                        ui.colored_label(Color32::GREEN, format!("OK: Safe to run ({} ctx fits cleanly).", self.ctx_tokens));
                    }

                    ui.separator();
                    ui.heading("Inference Tuning");
                    ui.add(egui::Slider::new(&mut self.temperature, 0.0..=2.0).text("Temperature"));
                    ui.add(egui::Slider::new(&mut self.top_p, 0.1..=1.0).text("Top-P"));
                    ui.add(egui::Slider::new(&mut self.max_tokens, 128..=16384).text("Max Output Tokens"));
                    ui.add(egui::Slider::new(&mut self.gpu_layers, 0..=80).text("GPU Layers"));
                    ui.add(egui::Slider::new(&mut self.cpu_threads, 1..=32).text("CPU Threads"));
                });
            }
        });

        self.draw_glow_cursor(ctx);
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SPS Forge v1.6 — Native Standalone")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([640.0, 140.0]),
        ..Default::default()
    };
    eframe::run_native("SPS Forge", options, Box::new(|_cc| Ok(Box::new(ForgeApp::default()))))
}
