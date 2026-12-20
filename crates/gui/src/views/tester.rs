use crate::theme::{
    ar, card_frame, status_pill, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN, BORDER, PS_CIRCLE,
    PS_CROSS, PS_SQUARE, PS_TRIANGLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::AppState;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rounding, Sense, Stroke};
use ps2patcher_core::{Ps2Button, RightAxisLayout};

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    let mut refresh = false;
    let mut start_capture: Option<Ps2Button> = None;
    let mut cancel_capture = false;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                if state.pad_connected {
                    status_pill(ui, "يد PS2 متصلة الآن", ACCENT_GREEN);
                } else {
                    status_pill(ui, "لا توجد يد متصلة", ACCENT_AMBER);
                }
                if ui.button(ar("تحديث الأيادي")).clicked() {
                    refresh = true;
                }
                if !state.devices.is_empty() {
                    let cur = state
                        .devices
                        .get(state.selected_dev_idx)
                        .map(|d| d.name.clone())
                        .unwrap_or_default();
                    ui.label(egui::RichText::new(cur).color(TEXT_MUTED));
                }
            });

            ui.add_space(8.0);
            let desired = vec2(ui.available_width().max(460.0), 210.0);
            let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
            draw_preview(ui.painter(), rect, state);
        });

        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new(ar("إعدادات الأزرار والعصي (تُحفظ داخل ملف اللعبة ps2_controller.ini)"))
                    .color(TEXT_PRIMARY)
                    .size(15.0)
                    .strong(),
            );
            ui.add_space(6.0);

            if let Some(target) = state.capture_slot {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(ar(&format!(
                            "اضغط الزر المطلوب لربط {}...",
                            target.label()
                        )))
                        .color(ACCENT_AMBER)
                        .strong(),
                    );
                    if ui.button(ar("إلغاء")).clicked() {
                        cancel_capture = true;
                    }
                });
                ui.add_space(4.0);
            }

            let btn_map = state.config.button_map;
            let raw_mask = state.raw_pad.buttons;
            egui::Grid::new("patcher_btn_map")
                .num_columns(3)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for btn in Ps2Button::ALL {
                        let hw = btn_map[btn.index()];
                        let active = (raw_mask & (1u32 << (hw as u32))) != 0;
                        ui.label(
                            egui::RichText::new(btn.label())
                                .color(if active { ACCENT_GREEN } else { TEXT_PRIMARY })
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(format!("HW #{}", hw + 1))
                                .monospace()
                                .color(TEXT_MUTED),
                        );
                        let is_this = state.capture_slot == Some(btn);
                        if ui.button(ar(if is_this { "جاري الالتقاط..." } else { "التقاط" })).clicked() {
                            start_capture = Some(btn);
                        }
                        ui.end_row();
                    }
                });

            ui.add_space(10.0);
            ui.add(
                egui::Slider::new(&mut state.config.deadzone, 0.0..=0.40)
                    .text(ar("المنطقة الميتة (Deadzone)")),
            );
            ui.add(
                egui::Slider::new(&mut state.config.sensitivity, 0.5..=1.5)
                    .text(ar("الحساسية")),
            );
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.config.invert_ly, ar("عكس العصا اليسرى Y"));
                ui.checkbox(&mut state.config.invert_ry, ar("عكس العصا اليمنى Y"));
                ui.checkbox(&mut state.config.swap_sticks, ar("تبديل العصي"));
            });
            ui.checkbox(
                &mut state.config.swap_dpad_left_stick,
                ar("تبديل الأسهم (D-Pad) مع العصا اليسرى"),
            );
            ui.horizontal(|ui| {
                ui.label(ar("محاور العصا اليمنى:"));
                for layout in [
                    RightAxisLayout::ZAndR,
                    RightAxisLayout::RAndZ,
                    RightAxisLayout::UAndV,
                ] {
                    if ui
                        .selectable_label(state.config.right_axis == layout, ar(layout.label()))
                        .clicked()
                    {
                        state.config.right_axis = layout;
                    }
                }
            });
        });
    });

    if refresh {
        state.refresh_devices();
    }
    if let Some(btn) = start_capture {
        state.capture_slot = Some(btn);
    }
    if cancel_capture {
        state.capture_slot = None;
    }
}

fn draw_preview(p: &egui::Painter, rect: egui::Rect, state: &AppState) {
    let cx = rect.center().x;
    let cy = rect.center().y + 6.0;
    let scale = (360.0_f32.min(rect.width() - 24.0)) / 360.0;
    let pt = |dx: f32, dy: f32| pos2(cx + dx * scale, cy + dy * scale);
    let r = |v: f32| v * scale;

    let body = egui::Rect::from_center_size(pt(0.0, -6.0), vec2(r(310.0), r(104.0)));
    p.rect_filled(body, Rounding::same(r(48.0)), Color32::from_rgb(24, 33, 56));
    p.rect_stroke(body, Rounding::same(r(48.0)), Stroke::new(1.6, BORDER));

    let raw = state.raw_pad;
    let is_down = |btn: Ps2Button| -> bool {
        let hw = state.config.button_map[btn.index()] as u32;
        hw < 32 && (raw.buttons & (1u32 << hw)) != 0
    };

    let draw_face = |c: egui::Pos2, sym: &str, col: Color32, active: bool| {
        p.circle_filled(c, r(14.0), if active { col } else { Color32::from_rgb(32, 42, 68) });
        p.circle_stroke(c, r(14.0), Stroke::new(1.6, col));
        p.text(
            c,
            Align2::CENTER_CENTER,
            sym,
            FontId::proportional(r(15.0)),
            if active { Color32::BLACK } else { col },
        );
    };

    draw_face(pt(108.0, -28.0), "△", PS_TRIANGLE, is_down(Ps2Button::Triangle));
    draw_face(pt(130.0, -6.0), "○", PS_CIRCLE, is_down(Ps2Button::Circle));
    draw_face(pt(108.0, 16.0), "×", PS_CROSS, is_down(Ps2Button::Cross));
    draw_face(pt(86.0, -6.0), "□", PS_SQUARE, is_down(Ps2Button::Square));

    let draw_stick = |c: egui::Pos2, x: f32, y: f32, tag: &str| {
        p.circle_filled(c, r(24.0), Color32::from_rgb(16, 22, 38));
        p.circle_stroke(c, r(24.0), Stroke::new(1.4, BORDER));
        let knob = c + vec2(x.clamp(-1.0, 1.0) * r(12.0), y.clamp(-1.0, 1.0) * r(12.0));
        p.circle_filled(knob, r(12.0), ACCENT_BLUE);
        p.text(knob, Align2::CENTER_CENTER, tag, FontId::proportional(r(10.0)), Color32::WHITE);
    };
    draw_stick(pt(-46.0, 18.0), raw.lx, raw.ly, "L");
    draw_stick(pt(46.0, 18.0), raw.rx, raw.ry, "R");
}
