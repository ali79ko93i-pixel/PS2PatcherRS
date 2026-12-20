use crate::theme::{
    ar, card_frame, status_pill, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED,
    BORDER, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::AppState;
use eframe::egui::{self, vec2, Color32, Rounding, Stroke};

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    let mut browse_clicked = false;
    let mut scan_clicked = false;
    let mut patch_clicked = false;
    let mut uninstall_clicked = false;
    let mut refresh_log_clicked = false;
    let mut clear_log_clicked = false;
    let mut save_ini_clicked = false;
    let mut open_folder_clicked = false;
    let mut new_exe_idx: Option<usize> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new(ar("1. اختر مجلد اللعبة"))
                    .color(TEXT_PRIMARY)
                    .size(16.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(ar(
                    "تفحص الأداة ملفات .exe وإضافات Unity/Plugins وتُضيف الوسيط المطابق مع دعم XInputGetStateEx (@100).",
                ))
                .color(TEXT_MUTED)
                .size(12.5),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.game_dir_input)
                        .desired_width((ui.available_width() - 210.0).max(200.0))
                        .hint_text("C:\\Games\\YourGame"),
                );
                if ui.button(ar("اختيار مجلد")).clicked() {
                    browse_clicked = true;
                }
                if ui.button(ar("فحص")).clicked() {
                    scan_clicked = true;
                }
            });
        });

        ui.add_space(10.0);

        if let Some(ref rep) = state.scan {
            card_frame().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(ar("2. نتيجة الفحص"))
                            .color(TEXT_PRIMARY)
                            .size(16.0)
                            .strong(),
                    );
                    status_pill(ui, &rep.detected_engine, ACCENT_BLUE);
                    if rep.already_patched {
                        status_pill(ui, "معدّلة", ACCENT_GREEN);
                    }
                    if !rep.plugin_dirs.is_empty() {
                        status_pill(
                            ui,
                            &format!("مجلدات Plugins: {}", rep.plugin_dirs.len()),
                            ACCENT_AMBER,
                        );
                    }
                    if !rep.sdl_db_files.is_empty() {
                        status_pill(
                            ui,
                            &format!("SDL DB: {}", rep.sdl_db_files.len()),
                            ACCENT_CYAN,
                        );
                    }
                });
                ui.add_space(8.0);

                if rep.exes.is_empty() {
                    ui.label(
                        egui::RichText::new(ar("لم يتم العثور على ملف تشغيل (.exe) مناسب داخل هذا المجلد."))
                            .color(ACCENT_RED),
                    );
                } else {
                    for (i, exe) in rep.exes.iter().enumerate() {
                        let selected = i == state.selected_exe_idx;
                        let imports_text = if exe.xinput_imports.is_empty() {
                            "XInput ديناميكي (xinput1_3 & 1_4 & 9_1_0)".to_string()
                        } else {
                            exe.xinput_imports.join(", ")
                        };
                        let bg = if selected {
                            ACCENT_BLUE.linear_multiply(0.18)
                        } else {
                            Color32::from_rgb(18, 24, 42)
                        };
                        egui::Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0, if selected { ACCENT_BLUE } else { BORDER }))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.selectable_label(selected, &exe.rel_name).clicked() {
                                        new_exe_idx = Some(i);
                                    }
                                    status_pill(ui, exe.arch.label(), ACCENT_CYAN);
                                    ui.label(
                                        egui::RichText::new(ar(&imports_text))
                                            .color(TEXT_MUTED)
                                            .size(12.0),
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }
                }

                if !rep.conflict_warnings.is_empty() {
                    ui.add_space(6.0);
                    for w in &rep.conflict_warnings {
                        ui.label(egui::RichText::new(ar(&format!("⚠ {}", w))).color(ACCENT_AMBER).size(12.5));
                    }
                }
                ui.add_space(6.0);
                if !rep.sdl_db_files.is_empty() {
                    ui.checkbox(
                        &mut state.patch_sdl,
                        ar("إضافة تعريف يد PS2 إلى gamecontrollerdb.txt أيضاً"),
                    );
                }
                ui.checkbox(
                    &mut state.config.debug_log,
                    ar("تفعيل سجل التشخيص (ps2_proxy_log.txt) داخل مجلد اللعبة"),
                );

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let patch_btn = egui::Button::new(
                        egui::RichText::new(ar("تفعيل دعم PS2 في اللعبة"))
                            .color(Color32::from_rgb(10, 14, 24))
                            .size(14.5)
                            .strong(),
                    )
                    .fill(ACCENT_GREEN)
                    .min_size(vec2(200.0, 38.0))
                    .rounding(Rounding::same(10.0));
                    if ui.add_enabled(!rep.exes.is_empty(), patch_btn).clicked() {
                        patch_clicked = true;
                    }

                    if rep.already_patched {
                        let undo_btn = egui::Button::new(
                            egui::RichText::new(ar("إزالة التعديل واسترجاع الأصل"))
                                .color(ACCENT_RED)
                                .strong(),
                        )
                        .min_size(vec2(180.0, 38.0))
                        .rounding(Rounding::same(10.0));
                        if ui.add(undo_btn).clicked() {
                            uninstall_clicked = true;
                        }
                    }
                    if rep.already_patched && ui.button(ar("حفظ الإعدادات فوراً")).clicked() {
                        save_ini_clicked = true;
                    }
                    if ui.button(ar("فتح المجلد")).clicked() {
                        open_folder_clicked = true;
                    }
                    if ui.button(ar("تحديث السجل")).clicked() {
                        refresh_log_clicked = true;
                    }
                    if state.proxy_log_preview.is_some() && ui.button(ar("مسح السجل")).clicked() {
                        clear_log_clicked = true;
                    }
                });
            });
        }

        if !state.last_actions.is_empty() {
            ui.add_space(10.0);
            card_frame().show(ui, |ui| {
                ui.label(
                    egui::RichText::new(ar("سجل العملية الأخيرة"))
                        .color(ACCENT_CYAN)
                        .size(14.5)
                        .strong(),
                );
                for act in &state.last_actions {
                    ui.label(egui::RichText::new(ar(&format!("• {}", act))).color(TEXT_PRIMARY));
                }
            });
        }

        if let Some(ref log_text) = state.proxy_log_preview {
            ui.add_space(10.0);
            card_frame().show(ui, |ui| {
                ui.label(
                    egui::RichText::new(ar("سجل تشخيص الوسيط (ps2_proxy_log.txt)"))
                        .color(ACCENT_AMBER)
                        .size(14.0)
                        .strong(),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut log_text.clone())
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                );
            });
        }
    });

    if browse_clicked {
        state.browse_and_scan();
    }
    if scan_clicked {
        state.run_scan();
    }
    if let Some(i) = new_exe_idx {
        state.selected_exe_idx = i;
        state.refresh_log();
    }
    if patch_clicked {
        state.run_patch();
    }
    if uninstall_clicked {
        state.run_uninstall();
    }
    if save_ini_clicked {
        state.save_ini_hot();
    }
    if open_folder_clicked {
        state.open_current_folder();
    }
    if refresh_log_clicked {
        state.refresh_log();
    }
    if clear_log_clicked {
        if let Some(ref rep) = state.scan {
            if let Some(exe) = rep.exes.get(state.selected_exe_idx) {
                ps2patcher_core::clear_proxy_log(&exe.path);
            }
        }
        state.proxy_log_preview = None;
    }
}
