//! Crisp vector-drawn UI icons inspired by Argus / Fluent UI (zero system emojis).

use egui::{pos2, vec2, Color32, Painter, Rect, Response, Sense, Stroke, Ui};

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    BrandLogo,
    Search,
    Pin,
    Minimize,
    Maximize,
    Close,
    Refresh,
    Sun,
    Moon,
    Sidebar,
    QuickBolt,
    Copy,
    Network,
    Wifi,
    Ethernet,
    Gateway,
    Dns,
    Hardware,
    Dhcp,
    Shield,
    Plus,
    Trash,
    Import,
    Export,
    Check,
    Ping,
}

pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    color: Color32,
    hover_bg: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, hover_bg);
    }
    let icon_rect = rect.shrink(size * 0.25);
    paint_icon(ui.painter(), icon, icon_rect, color);
    resp.on_hover_text(tooltip)
}

pub fn paint_badge_icon(
    ui: &mut Ui,
    icon: Icon,
    bg: Color32,
    fg: Color32,
    size: f32,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().rect_filled(rect, 7.0, bg);
    paint_icon(ui.painter(), icon, rect.shrink(size * 0.24), fg);
}

pub fn paint_icon(painter: &Painter, icon: Icon, r: Rect, color: Color32) {
    let stroke = Stroke::new(1.35_f32, color);
    let thin = Stroke::new(1.15_f32, color);
    let c = r.center();
    let w = r.width();
    let h = r.height();

    match icon {
        Icon::BrandLogo => {
            // 3x3 precision dot grid like Argus
            let step_x = w * 0.34;
            let step_y = h * 0.34;
            for gx in -1..=1 {
                for gy in -1..=1 {
                    let pt = pos2(c.x + gx as f32 * step_x, c.y + gy as f32 * step_y);
                    let rad = if gx == 0 && gy == 0 { w * 0.13 } else { w * 0.095 };
                    painter.circle_filled(pt, rad, color);
                }
            }
        }
        Icon::Search => {
            let circ_c = pos2(r.left() + w * 0.42, r.top() + h * 0.42);
            let rad = w * 0.30;
            painter.circle_stroke(circ_c, rad, stroke);
            painter.line_segment(
                [
                    pos2(circ_c.x + rad * 0.72, circ_c.y + rad * 0.72),
                    pos2(r.right() - w * 0.08, r.bottom() - h * 0.08),
                ],
                stroke,
            );
        }
        Icon::Pin => {
            painter.line_segment([pos2(r.left() + w * 0.25, r.top() + h * 0.2), pos2(r.right() - w * 0.25, r.top() + h * 0.2)], stroke);
            painter.line_segment([pos2(c.x, r.top() + h * 0.2), pos2(c.x, r.bottom() - h * 0.1)], stroke);
            painter.line_segment([pos2(r.left() + w * 0.2, c.y + h * 0.05), pos2(r.right() - w * 0.2, c.y + h * 0.05)], stroke);
        }
        Icon::Minimize => {
            painter.line_segment([pos2(r.left() + w * 0.1, c.y), pos2(r.right() - w * 0.1, c.y)], thin);
        }
        Icon::Maximize => {
            painter.rect_stroke(r.shrink(w * 0.12), 1.5, thin, egui::StrokeKind::Inside);
        }
        Icon::Close => {
            let s = r.shrink(w * 0.14);
            painter.line_segment([s.left_top(), s.right_bottom()], stroke);
            painter.line_segment([s.right_top(), s.left_bottom()], stroke);
        }
        Icon::Refresh => {
            let rad = w * 0.36;
            let n = 14;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let a = -0.5 + (i as f32 / (n - 1) as f32) * 5.0;
                pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, stroke));
            let tip = pos2(c.x + (-0.5_f32).cos() * rad, c.y + (-0.5_f32).sin() * rad);
            painter.line_segment([tip, pos2(tip.x - 3.5, tip.y - 1.5)], stroke);
            painter.line_segment([tip, pos2(tip.x - 0.5, tip.y - 4.0)], stroke);
        }
        Icon::Sun => {
            painter.circle_stroke(c, w * 0.22, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [
                        pos2(c.x + a.cos() * w * 0.34, c.y + a.sin() * h * 0.34),
                        pos2(c.x + a.cos() * w * 0.46, c.y + a.sin() * h * 0.46),
                    ],
                    thin,
                );
            }
        }
        Icon::Moon => {
            let rad = w * 0.34;
            let n = 16;
            let mut pts = Vec::with_capacity(n);
            for i in 0..n {
                let a = 0.6 + (i as f32 / (n - 1) as f32) * 4.5;
                pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Sidebar => {
            let box_r = r.shrink(w * 0.08);
            painter.rect_stroke(box_r, 2.0, stroke, egui::StrokeKind::Inside);
            let split_x = box_r.right() - box_r.width() * 0.34;
            painter.line_segment([pos2(split_x, box_r.top()), pos2(split_x, box_r.bottom())], thin);
        }
        Icon::QuickBolt => {
            let pts = vec![
                pos2(c.x + w * 0.08, r.top() + h * 0.06),
                pos2(r.left() + w * 0.16, c.y + h * 0.04),
                pos2(c.x + w * 0.02, c.y + h * 0.04),
                pos2(c.x - w * 0.08, r.bottom() - h * 0.06),
                pos2(r.right() - w * 0.16, c.y - h * 0.04),
                pos2(c.x - w * 0.02, c.y - h * 0.04),
                pos2(c.x + w * 0.08, r.top() + h * 0.06),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Copy => {
            let back = Rect::from_min_max(
                pos2(r.left() + w * 0.28, r.top() + h * 0.08),
                pos2(r.right() - w * 0.08, r.bottom() - h * 0.28),
            );
            let front = Rect::from_min_max(
                pos2(r.left() + w * 0.08, r.top() + h * 0.28),
                pos2(r.right() - w * 0.28, r.bottom() - h * 0.08),
            );
            painter.rect_stroke(back, 2.0, thin, egui::StrokeKind::Inside);
            painter.rect_stroke(front, 2.0, stroke, egui::StrokeKind::Inside);
        }
        Icon::Network | Icon::Ethernet => {
            let top_box = Rect::from_center_size(pos2(c.x, r.top() + h * 0.22), vec2(w * 0.30, h * 0.24));
            let bl = Rect::from_center_size(pos2(r.left() + w * 0.24, r.bottom() - h * 0.20), vec2(w * 0.26, h * 0.22));
            let br = Rect::from_center_size(pos2(r.right() - w * 0.24, r.bottom() - h * 0.20), vec2(w * 0.26, h * 0.22));
            painter.rect_stroke(top_box, 1.5, stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(bl, 1.5, stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(br, 1.5, stroke, egui::StrokeKind::Inside);
            painter.line_segment([pos2(c.x, top_box.bottom()), pos2(c.x, c.y + h * 0.04)], thin);
            painter.line_segment([pos2(bl.center().x, c.y + h * 0.04), pos2(br.center().x, c.y + h * 0.04)], thin);
            painter.line_segment([pos2(bl.center().x, c.y + h * 0.04), pos2(bl.center().x, bl.top())], thin);
            painter.line_segment([pos2(br.center().x, c.y + h * 0.04), pos2(br.center().x, br.top())], thin);
        }
        Icon::Wifi => {
            painter.circle_filled(pos2(c.x, r.bottom() - h * 0.16), w * 0.08, color);
            for scale in [0.26_f32, 0.44_f32] {
                let rad = w * scale;
                let mut pts = Vec::new();
                for i in 0..10 {
                    let a = -2.35 + (i as f32 / 9.0) * 1.56;
                    pts.push(pos2(c.x + a.cos() * rad, r.bottom() - h * 0.16 + a.sin() * rad));
                }
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        Icon::Gateway => {
            painter.circle_stroke(c, w * 0.36, stroke);
            painter.line_segment([pos2(r.left() + w * 0.14, c.y), pos2(r.right() - w * 0.14, c.y)], thin);
            painter.line_segment([pos2(c.x, r.top() + h * 0.14), pos2(c.x, r.bottom() - h * 0.14)], thin);
        }
        Icon::Dns => {
            for dy in [-0.24_f32, 0.24_f32] {
                let box_r = Rect::from_center_size(pos2(c.x, c.y + h * dy), vec2(w * 0.78, h * 0.32));
                painter.rect_stroke(box_r, 2.0, stroke, egui::StrokeKind::Inside);
                painter.circle_filled(pos2(box_r.left() + w * 0.14, box_r.center().y), 1.3, color);
            }
        }
        Icon::Hardware => {
            let core = r.shrink(w * 0.22);
            painter.rect_stroke(core, 2.0, stroke, egui::StrokeKind::Inside);
            for offset in [-0.14_f32, 0.14_f32] {
                painter.line_segment([pos2(c.x + w * offset, r.top() + 1.0), pos2(c.x + w * offset, core.top())], thin);
                painter.line_segment([pos2(c.x + w * offset, core.bottom()), pos2(c.x + w * offset, r.bottom() - 1.0)], thin);
                painter.line_segment([pos2(r.left() + 1.0, c.y + h * offset), pos2(core.left(), c.y + h * offset)], thin);
                painter.line_segment([pos2(core.right(), c.y + h * offset), pos2(r.right() - 1.0, c.y + h * offset)], thin);
            }
        }
        Icon::Dhcp => {
            painter.circle_stroke(c, w * 0.34, stroke);
            painter.line_segment([c, pos2(c.x, c.y - h * 0.20)], stroke);
            painter.line_segment([c, pos2(c.x + w * 0.16, c.y + h * 0.08)], stroke);
        }
        Icon::Shield => {
            let pts = vec![
                pos2(c.x, r.top() + h * 0.08),
                pos2(r.right() - w * 0.14, r.top() + h * 0.24),
                pos2(r.right() - w * 0.18, c.y + h * 0.14),
                pos2(c.x, r.bottom() - h * 0.08),
                pos2(r.left() + w * 0.18, c.y + h * 0.14),
                pos2(r.left() + w * 0.14, r.top() + h * 0.24),
                pos2(c.x, r.top() + h * 0.08),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Plus => {
            painter.line_segment([pos2(c.x, r.top() + h * 0.16), pos2(c.x, r.bottom() - h * 0.16)], stroke);
            painter.line_segment([pos2(r.left() + w * 0.16, c.y), pos2(r.right() - w * 0.16, c.y)], stroke);
        }
        Icon::Trash => {
            painter.line_segment([pos2(r.left() + w * 0.14, r.top() + h * 0.24), pos2(r.right() - w * 0.14, r.top() + h * 0.24)], stroke);
            let body = Rect::from_min_max(pos2(r.left() + w * 0.22, r.top() + h * 0.24), pos2(r.right() - w * 0.22, r.bottom() - h * 0.10));
            painter.rect_stroke(body, 1.5, stroke, egui::StrokeKind::Inside);
        }
        Icon::Import => {
            painter.line_segment([pos2(c.x, r.top() + h * 0.12), pos2(c.x, c.y + h * 0.16)], stroke);
            painter.line_segment([pos2(c.x - w * 0.18, c.y), pos2(c.x, c.y + h * 0.18)], stroke);
            painter.line_segment([pos2(c.x + w * 0.18, c.y), pos2(c.x, c.y + h * 0.18)], stroke);
            painter.line_segment([pos2(r.left() + w * 0.14, r.bottom() - h * 0.14), pos2(r.right() - w * 0.14, r.bottom() - h * 0.14)], stroke);
        }
        Icon::Export => {
            painter.line_segment([pos2(c.x, c.y + h * 0.16), pos2(c.x, r.top() + h * 0.12)], stroke);
            painter.line_segment([pos2(c.x - w * 0.18, r.top() + h * 0.30), pos2(c.x, r.top() + h * 0.12)], stroke);
            painter.line_segment([pos2(c.x + w * 0.18, r.top() + h * 0.30), pos2(c.x, r.top() + h * 0.12)], stroke);
            painter.line_segment([pos2(r.left() + w * 0.14, r.bottom() - h * 0.14), pos2(r.right() - w * 0.14, r.bottom() - h * 0.14)], stroke);
        }
        Icon::Check => {
            painter.line_segment([pos2(r.left() + w * 0.16, c.y), pos2(c.x - w * 0.05, r.bottom() - h * 0.22)], stroke);
            painter.line_segment([pos2(c.x - w * 0.05, r.bottom() - h * 0.22), pos2(r.right() - w * 0.14, r.top() + h * 0.22)], stroke);
        }
        Icon::Ping => {
            let pts = vec![
                pos2(r.left() + w * 0.06, c.y),
                pos2(r.left() + w * 0.28, c.y),
                pos2(c.x - w * 0.08, r.top() + h * 0.16),
                pos2(c.x + w * 0.08, r.bottom() - h * 0.16),
                pos2(r.right() - w * 0.26, c.y),
                pos2(r.right() - w * 0.06, c.y),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
}
