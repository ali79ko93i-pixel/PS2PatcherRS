use crate::theme::{
    ar, card_frame, status_pill, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, BORDER,
    PS_CIRCLE, PS_CROSS, PS_SQUARE, PS_TRIANGLE, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::AppState;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rounding, Sense, Stroke};
use ps2patcher_core::{Ps2Button, Ps2IniConfig, RightAxisLayout};

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    let mut refresh = false;
    let mut start_capture: Option<Ps2Button> = None;
    let mut cancel_capture = false;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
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
            let desired = vec2(ui.available_width().max(460.0), 220.0);
            let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
            draw_preview(ui.painter(), rect, state);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(ar("إشارة XInput التي تستلمها اللعبة:")).color(TEXT_MUTED).size(12.0));
                let raw_mask = state.raw_pad.buttons;
                for (btn, xlbl) in [
                    (Ps2Button::Cross, "A"),
                    (Ps2Button::Circle, "B"),
                    (Ps2Button::Square, "X"),
                    (Ps2Button::Triangle, "Y"),
                    (Ps2Button::L1, "LB"),
                    (Ps2Button::R1, "RB"),
                    (Ps2Button::L2, "LT"),
                    (Ps2Button::R2, "RT"),
                    (Ps2Button::Select, "BACK"),
                    (Ps2Button::Start, "START"),
                ] {
                    let hw = state.config.button_map[btn.index()] as u32;
                    let on = hw < 32 && (raw_mask & (1u32 << hw)) != 0;
                    status_pill(ui, xlbl, if on { ACCENT_GREEN } else { TEXT_MUTED });
                }
            });
        });

        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new(ar("قوالب سريعة للألعاب"))
                    .color(TEXT_PRIMARY)
                    .size(15.0)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button(ar("افتراضي (PS2 USB)")).clicked() {
                    state.config = Ps2IniConfig::default();
                }
                if ui.button(ar("منصات / Hollow Knight")).clicked() {
                    state.config = Ps2IniConfig::preset_platformer();
                }
                if ui.button(ar("ألعاب تصويب (FPS)")).clicked() {
                    state.config = Ps2IniConfig::preset_fps();
                }
                if ui.button(ar("ألعاب سباق")).clicked() {
                    state.config = Ps2IniConfig::preset_racing();
                }
            });
        });

        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new(ar("ربط الأزرار والمعايرة (تدعم التحديث الفوري داخل اللعبة)"))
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
                egui::Slider::new(&mut state.config.curve, 0.5..=2.5)
                    .text(ar("منحنى الاستجابة (Curve)")),
            );
            ui.add(
                egui::Slider::new(&mut state.config.sensitivity, 0.5..=1.5)
                    .text(ar("الحساسية")),
            );
            ui.add_space(6.0);
            let (cg_rect, _) = ui.allocate_exact_size(vec2(170.0, 90.0), Sense::hover());
            draw_curve_graph(ui.painter(), cg_rect, state.config.deadzone, state.config.curve, state.config.sensitivity);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(ar("منفذ اللاعب (XInput Slot):"));
                for slot in 0u32..4 {
                    if ui
                        .selectable_label(state.config.xinput_slot == slot, format!("P{}", slot + 1))
                        .clicked()
                    {
                        state.config.xinput_slot = slot;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut state.config.invert_ly, ar("عكس العصا اليسرى Y"));
                ui.checkbox(&mut state.config.invert_ry, ar("عكس العصا اليمنى Y"));
                ui.checkbox(&mut state.config.swap_sticks, ar("تبديل العصي"));
            });
            ui.checkbox(
                &mut state.config.swap_dpad_left_stick,
                ar("تبديل الأسهم (D-Pad) مع العصا اليسرى"),
            );
            ui.checkbox(
                &mut state.config.combo_swap_dpad,
                ar("تفعيل اختصار Select + L1 لتبديل D-Pad مع العصا أثناء اللعب"),
            );
            ui.horizontal_wrapped(|ui| {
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
    let scale = (390.0_f32.min(rect.width() - 24.0)) / 390.0;
    let pt = |dx: f32, dy: f32| pos2(cx + dx * scale, cy + dy * scale);
    let r = |v: f32| v * scale;

    let raw = state.raw_pad;
    let is_down = |btn: Ps2Button| -> bool {
        let hw = state.config.button_map[btn.index()] as u32;
        hw < 32 && (raw.buttons & (1u32 << hw)) != 0
    };

    // Shoulder buttons
    let draw_sh = |c: egui::Pos2, label: &str, active: bool| {
        let rr = egui::Rect::from_center_size(c, vec2(r(48.0), r(15.0)));
        p.rect_filled(rr, Rounding::same(5.0), if active { ACCENT_BLUE } else { Color32::from_rgb(28, 38, 66) });
        p.rect_stroke(rr, Rounding::same(5.0), Stroke::new(1.1, if active { ACCENT_CYAN } else { BORDER }));
        p.text(c, Align2::CENTER_CENTER, label, FontId::proportional(r(9.5)), Color32::WHITE);
    };
    draw_sh(pt(-114.0, -78.0), "L2", is_down(Ps2Button::L2));
    draw_sh(pt(-114.0, -60.0), "L1", is_down(Ps2Button::L1));
    draw_sh(pt(114.0, -78.0), "R2", is_down(Ps2Button::R2));
    draw_sh(pt(114.0, -60.0), "R1", is_down(Ps2Button::R1));

    let body = egui::Rect::from_center_size(pt(0.0, -4.0), vec2(r(326.0), r(108.0)));
    p.rect_filled(body, Rounding::same(r(50.0)), Color32::from_rgb(24, 33, 56));
    p.rect_stroke(body, Rounding::same(r(50.0)), Stroke::new(1.6, BORDER));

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
    draw_face(pt(114.0, -26.0), "△", PS_TRIANGLE, is_down(Ps2Button::Triangle));
    draw_face(pt(136.0, -4.0), "○", PS_CIRCLE, is_down(Ps2Button::Circle));
    draw_face(pt(114.0, 18.0), "×", PS_CROSS, is_down(Ps2Button::Cross));
    draw_face(pt(92.0, -4.0), "□", PS_SQUARE, is_down(Ps2Button::Square));

    // Analog sticks with LIVE DEADZONE RING visualization!
    let dz = state.config.deadzone.clamp(0.0, 0.45);
    let draw_stick = |c: egui::Pos2, x: f32, y: f32, tag: &str| {
        let outer = r(27.0);
        p.circle_filled(c, outer, Color32::from_rgb(14, 19, 34));
        p.circle_stroke(c, outer, Stroke::new(1.4, BORDER));
        // Deadzone ring
        if dz > 0.01 {
            p.circle_stroke(c, outer * dz, Stroke::new(1.0, ACCENT_AMBER.linear_multiply(0.75)));
        }
        let knob = c + vec2(x.clamp(-1.0, 1.0) * (outer * 0.55), y.clamp(-1.0, 1.0) * (outer * 0.55));
        p.circle_filled(knob, r(11.0), ACCENT_BLUE);
        p.text(knob, Align2::CENTER_CENTER, tag, FontId::proportional(r(9.5)), Color32::WHITE);
    };
    draw_stick(pt(-48.0, 20.0), raw.lx, raw.ly, "L");
    draw_stick(pt(48.0, 20.0), raw.rx, raw.ry, "R");

    // Animated D-Pad cross
    let pov = raw.pov;
    let (up, dn, lf, rt) = if pov != 0xFFFF && pov < 36000 {
        match ((pov + 2250) / 4500) % 8 {
            0 => (true, false, false, false),
            1 => (true, false, false, true),
            2 => (false, false, false, true),
            3 => (false, true, false, true),
            4 => (false, true, false, false),
            5 => (false, true, true, false),
            6 => (false, false, true, false),
            7 => (true, false, true, false),
            _ => (false, false, false, false),
        }
    } else {
        (false, false, false, false)
    };
    let draw_dp = |c: egui::Pos2, glyph: &str, active: bool| {
        let dr = egui::Rect::from_center_size(c, vec2(r(18.0), r(18.0)));
        p.rect_filled(dr, Rounding::same(4.0), if active { ACCENT_BLUE } else { Color32::from_rgb(34, 44, 70) });
        p.rect_stroke(dr, Rounding::same(4.0), Stroke::new(1.0, if active { ACCENT_CYAN } else { BORDER }));
        p.text(c, Align2::CENTER_CENTER, glyph, FontId::proportional(r(9.5)), if active { Color32::WHITE } else { TEXT_MUTED });
    };
    draw_dp(pt(-114.0, -24.0), "▲", up);
    draw_dp(pt(-114.0, 16.0), "▼", dn);
    draw_dp(pt(-134.0, -4.0), "◀", lf);
    draw_dp(pt(-94.0, -4.0), "▶", rt);
}

fn draw_curve_graph(p: &egui::Painter, rect: egui::Rect, deadzone: f32, curve: f32, sens: f32) {
    p.rect_filled(rect, Rounding::same(6.0), Color32::from_rgb(12, 16, 30));
    p.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0, BORDER));
    let pad = 6.0;
    let w = (rect.width() - pad * 2.0).max(1.0);
    let h = (rect.height() - pad * 2.0).max(1.0);
    let mut pts = Vec::with_capacity(33);
    for i in 0..=32 {
        let x = (i as f32) / 32.0;
        let y = if x <= deadzone {
            0.0
        } else {
            let n = ((x - deadzone) / (1.0 - deadzone).max(0.01)).clamp(0.0, 1.0);
            (n.powf(curve.clamp(0.5, 3.0)) * sens).clamp(0.0, 1.0)
        };
        pts.push(pos2(rect.left() + pad + x * w, rect.bottom() - pad - y * h));
    }
    p.add(egui::Shape::line(pts, Stroke::new(2.0, ACCENT_CYAN)));
    // Deadzone marker line
    let dz_x = rect.left() + pad + deadzone.clamp(0.0, 0.45) * w;
    p.line_segment(
        [pos2(dz_x, rect.top() + pad), pos2(dz_x, rect.bottom() - pad)],
        Stroke::new(1.0, ACCENT_AMBER.linear_multiply(0.7)),
    );
}
