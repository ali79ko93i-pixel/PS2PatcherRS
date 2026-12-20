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
    let mut new_exe_idx: Option<usize> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        // Folder picker & scan card
        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new(ar("1. اختر مجلد اللعبة"))
                    .color(TEXT_PRIMARY)
                    .size(16.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(ar(
                    "تفحص الأداة ملفات اللعبة تلقائياً لتضيف دعم يد PS2 بجانب ملف تشغيلها — بدون الحاجة لفتح التطبيق أثناء اللعب.",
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
                        status_pill(ui, "معدّلة سابقاً", ACCENT_GREEN);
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
                    ui.label(
                        egui::RichText::new(ar("اختر ملف تشغيل اللعبة الرئيسي:"))
                            .color(TEXT_MUTED)
                            .size(12.5),
                    );
                    ui.add_space(4.0);
                    for (i, exe) in rep.exes.iter().enumerate() {
                        let selected = i == state.selected_exe_idx;
                        let imports_text = if exe.xinput_imports.is_empty() {
                            "XInput ديناميكي (سيُضاف xinput1_3 & xinput1_4)".to_string()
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
                                ui.horizontal(|ui| {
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

                if !rep.config_hints.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(ar(&format!(
                            "ملفات إعدادات تحكم مكتشفة: {}",
                            rep.config_hints.len()
                        )))
                        .color(ACCENT_AMBER)
                        .size(12.5),
                    );
                }

                ui.add_space(8.0);
                if !rep.sdl_db_files.is_empty() {
                    ui.checkbox(
                        &mut state.patch_sdl,
                        ar("إضافة تعريف يد PS2 إلى gamecontrollerdb.txt أيضاً"),
                    );
                }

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
                ui.add_space(4.0);
                for act in &state.last_actions {
                    ui.label(egui::RichText::new(ar(&format!("• {}", act))).color(TEXT_PRIMARY));
                }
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
    }
    if patch_clicked {
        state.run_patch();
    }
    if uninstall_clicked {
        state.run_uninstall();
    }
}
