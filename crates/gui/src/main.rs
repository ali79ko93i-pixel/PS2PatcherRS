#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod theme;
mod views;

use eframe::egui::{self, vec2, IconData, RichText, Stroke};
use ps2patcher_core::{
    list_devices, load_ini_from_exe, load_library, open_folder_in_explorer, patch_game, poll_device, read_proxy_log, remove_library_entry, save_ini_only, scan_game_folder,
    uninstall_patch, upsert_library_entry, GameScanReport, JoystickDevice, LibraryEntry, Ps2Button,
    Ps2IniConfig, RawPadState,
};
use std::path::PathBuf;
use std::time::Duration;
use theme::{ar, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_PANEL, BORDER, TEXT_MUTED, TEXT_PRIMARY};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Patcher,
    Controller,
    Library,
}

pub struct AppState {
    pub tab: ActiveTab,
    pub game_dir_input: String,
    pub scan: Option<GameScanReport>,
    pub selected_exe_idx: usize,
    pub patch_sdl: bool,
    pub config: Ps2IniConfig,
    pub devices: Vec<JoystickDevice>,
    pub selected_dev_idx: usize,
    pub raw_pad: RawPadState,
    pub pad_connected: bool,
    pub capture_slot: Option<Ps2Button>,
    pub library: Vec<LibraryEntry>,
    pub last_actions: Vec<String>,
    pub proxy_log_preview: Option<String>,
    pub last_notice: Option<(String, bool)>,
}

impl AppState {
    fn new() -> Self {
        let devices = list_devices();
        let selected_dev_idx = devices
            .iter()
            .position(|d| d.looks_like_ps2)
            .unwrap_or(0);
        let library = load_library();
        Self {
            tab: ActiveTab::Patcher,
            game_dir_input: String::new(),
            scan: None,
            selected_exe_idx: 0,
            patch_sdl: true,
            config: Ps2IniConfig::default(),
            devices,
            selected_dev_idx,
            raw_pad: RawPadState::default(),
            pad_connected: false,
            capture_slot: None,
            library,
            last_actions: Vec::new(),
            proxy_log_preview: None,
            last_notice: None,
        }
    }

    pub fn refresh_devices(&mut self) {
        self.devices = list_devices();
        if self.selected_dev_idx >= self.devices.len() {
            self.selected_dev_idx = self
                .devices
                .iter()
                .position(|d| d.looks_like_ps2)
                .unwrap_or(0);
        }
    }

    pub fn selected_device(&self) -> Option<&JoystickDevice> {
        self.devices.get(self.selected_dev_idx)
    }

    pub fn browse_and_scan(&mut self) {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            self.game_dir_input = folder.display().to_string();
            self.run_scan();
        }
    }

    pub fn run_scan(&mut self) {
        let path = PathBuf::from(self.game_dir_input.trim());
        match scan_game_folder(&path) {
            Ok(rep) => {
                let exe_count = rep.exes.len();
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Game")
                    .to_string();
                upsert_library_entry(
                    &mut self.library,
                    LibraryEntry {
                        name,
                        path: path.clone(),
                        engine: rep.detected_engine.clone(),
                        patched: rep.already_patched,
                    },
                );
                self.selected_exe_idx = rep.recommended_exe_idx.unwrap_or(0);
                if let Some(loaded) = rep.exes.get(self.selected_exe_idx).and_then(|e| load_ini_from_exe(&e.path)) {
                    self.config = loaded;
                }
                self.proxy_log_preview = rep
                    .exes
                    .get(self.selected_exe_idx)
                    .and_then(|e| read_proxy_log(&e.path));
                self.last_notice = Some((
                    format!("تم الفحص: {} ملف تشغيل ({})", exe_count, rep.detected_engine),
                    false,
                ));
                self.scan = Some(rep);
                self.last_actions.clear();
            }
            Err(e) => {
                self.last_notice = Some((e.to_string(), true));
                self.scan = None;
            }
        }
    }

    pub fn save_ini_hot(&mut self) {
        let Some(ref rep) = self.scan else {
            self.last_notice = Some(("افحص مجلد اللعبة أولاً".to_string(), true));
            return;
        };
        let Some(exe) = rep.exes.get(self.selected_exe_idx) else {
            return;
        };
        match save_ini_only(&exe.path, &self.config) {
            Ok(_) => {
                self.last_notice = Some((
                    "تم حفظ ps2_controller.ini — سيتطبّق فوراً داخل اللعبة (Hot-Reload).".to_string(),
                    false,
                ));
            }
            Err(e) => {
                self.last_notice = Some((e.to_string(), true));
            }
        }
    }

    pub fn open_current_folder(&self) {
        if let Some(ref rep) = self.scan {
            open_folder_in_explorer(&rep.game_dir);
        }
    }

    pub fn remove_from_library(&mut self, path: &PathBuf) {
        remove_library_entry(&mut self.library, path);
    }

    pub fn refresh_log(&mut self) {
        self.proxy_log_preview = self
            .scan
            .as_ref()
            .and_then(|rep| rep.exes.get(self.selected_exe_idx))
            .and_then(|e| read_proxy_log(&e.path));
    }

    pub fn run_patch(&mut self) {
        let Some(ref rep) = self.scan else {
            self.last_notice = Some(("افحص مجلد اللعبة أولاً".to_string(), true));
            return;
        };
        let (vid, pid, pad_name) = match self.selected_device() {
            Some(d) => (d.vid, d.pid, d.name.clone()),
            None => (0x0810, 0x0001, "PS2 USB Gamepad".to_string()),
        };
        match patch_game(
            rep,
            self.selected_exe_idx,
            &self.config,
            vid,
            pid,
            &pad_name,
            self.patch_sdl,
        ) {
            Ok(actions) => {
                self.last_actions = actions;
                let dir = rep.game_dir.clone();
                if let Ok(updated) = scan_game_folder(&dir) {
                    let name = dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Game")
                        .to_string();
                    upsert_library_entry(
                        &mut self.library,
                        LibraryEntry {
                            name,
                            path: dir,
                            engine: updated.detected_engine.clone(),
                            patched: true,
                        },
                    );
                    self.scan = Some(updated);
                }
                self.last_notice = Some((
                    "تم التفعيل! أغلق التطبيق وشغّل اللعبة مباشرة.".to_string(),
                    false,
                ));
            }
            Err(e) => {
                self.last_notice = Some((e.to_string(), true));
            }
        }
    }

    pub fn run_uninstall(&mut self) {
        let Some(ref rep) = self.scan else {
            return;
        };
        let dir = rep.game_dir.clone();
        match uninstall_patch(&dir) {
            Ok(count) => {
                self.last_actions = vec![format!("تم استرجاع/إزالة {} ملف بنجاح", count)];
                if let Ok(updated) = scan_game_folder(&dir) {
                    let name = dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Game")
                        .to_string();
                    upsert_library_entry(
                        &mut self.library,
                        LibraryEntry {
                            name,
                            path: dir,
                            engine: updated.detected_engine.clone(),
                            patched: false,
                        },
                    );
                    self.scan = Some(updated);
                }
                self.last_notice = Some(("تمت إزالة التعديل واسترجاع الملفات الأصلية".to_string(), false));
            }
            Err(e) => {
                self.last_notice = Some((e.to_string(), true));
            }
        }
    }

    fn poll_input(&mut self) {
        let joy_id = self.selected_device().map(|d| d.id).unwrap_or(0);
        if let Some(raw) = poll_device(joy_id, self.config.right_axis) {
            self.pad_connected = true;
            self.raw_pad = raw;
            if let Some(target) = self.capture_slot {
                if raw.buttons != 0 {
                    for hw in 0u8..32 {
                        if (raw.buttons & (1u32 << (hw as u32))) != 0 {
                            self.config.button_map[target.index()] = hw;
                            self.capture_slot = None;
                            self.last_notice = Some((
                                format!("تم ربط {} بالزر رقم {}", target.label(), hw + 1),
                                false,
                            ));
                            break;
                        }
                    }
                }
            }
        } else {
            self.pad_connected = false;
            self.raw_pad = RawPadState::default();
        }
    }
}

struct Ps2PatcherApp {
    state: AppState,
}

impl Ps2PatcherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        Self {
            state: AppState::new(),
        }
    }
}

impl eframe::App for Ps2PatcherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.state.poll_input();
        ctx.request_repaint_after(Duration::from_millis(24));

        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(egui::Margin::symmetric(18.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("PS2PatcherRS")
                            .color(ACCENT_CYAN)
                            .size(18.0)
                            .strong(),
                    );
                    ui.label(RichText::new("v3.0").color(TEXT_MUTED).size(12.0));
                    ui.add_space(22.0);
                    for (tab, label) in [
                        (ActiveTab::Patcher, "فحص وتعديل"),
                        (ActiveTab::Controller, "ضبط اليد"),
                        (ActiveTab::Library, "مكتبة الألعاب"),
                    ] {
                        let active = self.state.tab == tab;
                        let text = RichText::new(ar(label))
                            .color(if active { ACCENT_BLUE } else { TEXT_PRIMARY })
                            .strong();
                        if ui.selectable_label(active, text).clicked() {
                            self.state.tab = tab;
                        }
                    }
                });
            });

        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .inner_margin(egui::Margin::symmetric(16.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some((ref msg, is_err)) = self.state.last_notice {
                        let col = if is_err { ACCENT_RED } else { ACCENT_GREEN };
                        ui.label(RichText::new(ar(msg)).color(col).size(12.5));
                    } else {
                        ui.label(
                            RichText::new(ar("اختر مجلد اللعبة لإضافة دعم يد PS2 مباشرةً — بدون برنامج في الخلفية."))
                                .color(TEXT_MUTED)
                                .size(12.0),
                        );
                    }
                });
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.state.tab {
            ActiveTab::Patcher => views::patcher::show(ui, &mut self.state),
            ActiveTab::Controller => views::tester::show(ui, &mut self.state),
            ActiveTab::Library => views::library::show(ui, &mut self.state),
        });
    }
}

fn load_window_icon() -> Option<IconData> {
    let raw = include_bytes!("../assets/icon_32.rgba");
    if raw.len() == 32 * 32 * 4 {
        Some(IconData {
            rgba: raw.to_vec(),
            width: 32,
            height: 32,
        })
    } else {
        None
    }
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("PS2PatcherRS v3.0")
        .with_inner_size(vec2(900.0, 610.0))
        .with_min_inner_size(vec2(740.0, 490.0));
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "PS2PatcherRS",
        options,
        Box::new(|cc| Ok(Box::new(Ps2PatcherApp::new(cc)))),
    )
}
