use crate::theme::{ar, card_frame, status_pill, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BORDER, TEXT_MUTED, TEXT_PRIMARY};
use crate::{ActiveTab, AppState};
use eframe::egui::{self, Color32, Rounding, Stroke};
use ps2patcher_core::{auto_discover_games, open_folder_in_explorer, upsert_library_entry};
use std::path::PathBuf;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    let mut open_path: Option<String> = None;
    let mut explorer_path: Option<PathBuf> = None;
    let mut remove_path: Option<PathBuf> = None;
    let mut auto_scan_clicked = false;
    let mut pick_root_clicked = false;
    let mut batch_patch_clicked = false;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(ar("مكتبة الألعاب المحفوظة"))
                        .color(TEXT_PRIMARY)
                        .size(16.0)
                        .strong(),
                );
                let scan_btn = egui::Button::new(
                    egui::RichText::new(ar("بحث تلقائي عن الألعاب"))
                        .color(Color32::from_rgb(10, 14, 24))
                        .strong(),
                )
                .fill(ACCENT_CYAN);
                if ui.add(scan_btn).clicked() {
                    auto_scan_clicked = true;
                }
                if ui.button(ar("مسح مجلد ألعاب آخر")).clicked() {
                    pick_root_clicked = true;
                }
                if !state.library.is_empty() && ui.button(ar("تعديل كل الألعاب غير المعدّلة")).clicked() {
                    batch_patch_clicked = true;
                }
            });
            ui.label(
                egui::RichText::new(ar("يبحث تلقائياً في C/D/E/F:\\Games وSteam وEpic وGOG ويضيف كل الألعاب المكتشفة."))
                    .color(TEXT_MUTED)
                    .size(12.5),
            );
            ui.add_space(10.0);

            if state.library.is_empty() {
                ui.label(
                    egui::RichText::new(ar("اضغط «بحث تلقائي عن الألعاب» لاكتشاف ألعابك، أو افحص لعبة يدوياً من «فحص وتعديل»."))
                        .color(TEXT_MUTED),
                );
            } else {
                for entry in &state.library {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 24, 42))
                        .stroke(Stroke::new(1.0, BORDER))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(&entry.name)
                                        .color(TEXT_PRIMARY)
                                        .size(14.5)
                                        .strong(),
                                );
                                status_pill(ui, &entry.engine, ACCENT_BLUE);
                                if entry.patched {
                                    status_pill(ui, "معدّلة", ACCENT_GREEN);
                                }
                                if ui.button(ar("فتح")).clicked() {
                                    open_path = Some(entry.path.display().to_string());
                                }
                                if ui.button(ar("المجلد")).clicked() {
                                    explorer_path = Some(entry.path.clone());
                                }
                                let del = egui::Button::new(egui::RichText::new(ar("حذف")).color(ACCENT_RED));
                                if ui.add(del).clicked() {
                                    remove_path = Some(entry.path.clone());
                                }
                            });
                            ui.label(
                                egui::RichText::new(entry.path.display().to_string())
                                    .color(TEXT_MUTED)
                                    .size(11.5),
                            );
                        });
                    ui.add_space(6.0);
                }
            }
        });
    });

    if auto_scan_clicked {
        let found = auto_discover_games(&[]);
        let count = found.len();
        for entry in found {
            upsert_library_entry(&mut state.library, entry);
        }
        state.last_notice = Some((
            if count > 0 {
                format!("تم اكتشاف وإضافة {} لعبة تلقائياً", count)
            } else {
                "لم يتم العثور على ألعاب في المجلدات الشائعة — جرّب «مسح مجلد ألعاب آخر»".to_string()
            },
            count == 0,
        ));
    }
    if pick_root_clicked {
        if let Some(root_dir) = rfd::FileDialog::new().pick_folder() {
            let found = auto_discover_games(&[root_dir]);
            let count = found.len();
            for entry in found {
                upsert_library_entry(&mut state.library, entry);
            }
            state.last_notice = Some((
                format!("تم اكتشاف وإضافة {} لعبة من المجلد المحدد", count),
                count == 0,
            ));
        }
    }
    if batch_patch_clicked {
        let (vid, pid, pad_name) = match state.selected_device() {
            Some(d) => (d.vid, d.pid, d.name.clone()),
            None => (0x0810, 0x0001, "PS2 USB Gamepad".to_string()),
        };
        let mut ok_count = 0usize;
        let mut fail_count = 0usize;
        for entry in &mut state.library {
            if entry.patched {
                continue;
            }
            if let Ok(rep) = ps2patcher_core::scan_game_folder(&entry.path) {
                if let Some(idx) = rep.recommended_exe_idx {
                    match ps2patcher_core::patch_game(&rep, idx, &state.config, vid, pid, &pad_name, state.patch_sdl) {
                        Ok(_) => {
                            entry.patched = true;
                            ok_count += 1;
                        }
                        Err(_) => {
                            fail_count += 1;
                        }
                    }
                }
            }
        }
        ps2patcher_core::save_library(&state.library);
        state.last_notice = Some((
            format!("تم تعديل {} لعبة بنجاح (فشل: {})", ok_count, fail_count),
            fail_count > 0 && ok_count == 0,
        ));
    }
    if let Some(p) = open_path {
        state.game_dir_input = p;
        state.tab = ActiveTab::Patcher;
        state.run_scan();
    }
    if let Some(p) = explorer_path {
        open_folder_in_explorer(&p);
    }
    if let Some(p) = remove_path {
        state.remove_from_library(&p);
    }
}
