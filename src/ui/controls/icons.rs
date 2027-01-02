//! Vector-drawn 16px Fluent System Icons rendered directly via `egui::Painter`.
//!
//! Guarantees razor-sharp rendering across Windows 10/11 and Linux at any DPI without relying
//! on external icon fonts or broken Unicode glyph fallbacks.

use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluentIcon {
    Hamburger,
    Profiles,
    Adapter,
    Diagnostics,
    Settings,
    GlobeIp,
    DnsServer,
    Shield,
    Terminal,
    ChevronDown,
    ChevronUp,
    Refresh,
    Plus,
    Copy,
    Check,
    Warning,
    Error,
    Info,
}

pub fn paint_fluent_icon(ui: &mut Ui, icon: FluentIcon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    draw_fluent_icon_in_rect(ui.painter(), rect, icon, color);
}

pub fn draw_fluent_icon_in_rect(painter: &Painter, rect: Rect, icon: FluentIcon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let ox = rect.center().x - 8.0 * s;
    let oy = rect.center().y - 8.0 * s;
    let pt = |x: f32, y: f32| -> Pos2 { pos2(ox + x * s, oy + y * s) };
    let r = |x: f32, y: f32, w: f32, h: f32| -> Rect {
        Rect::from_min_size(pt(x, y), vec2(w * s, h * s))
    };
    let stroke = Stroke::new((1.35_f32 * s).max(1.1_f32), color);

    match icon {
        FluentIcon::Hamburger => {
            painter.line_segment([pt(2.5, 4.25), pt(13.5, 4.25)], stroke);
            painter.line_segment([pt(2.5, 8.0), pt(13.5, 8.0)], stroke);
            painter.line_segment([pt(2.5, 11.75), pt(13.5, 11.75)], stroke);
        }
        FluentIcon::Profiles => {
            painter.rect_stroke(
                r(2.2, 2.5, 11.6, 11.0),
                CornerRadius::same((2.0 * s).round().max(1.0) as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.line_segment([pt(5.0, 6.0), pt(11.0, 6.0)], stroke);
            painter.line_segment([pt(5.0, 8.5), pt(11.0, 8.5)], stroke);
            painter.line_segment([pt(5.0, 11.0), pt(8.8, 11.0)], stroke);
        }
        FluentIcon::Adapter => {
            painter.rect_stroke(
                r(2.0, 3.0, 12.0, 8.2),
                CornerRadius::same((1.8 * s).round().max(1.0) as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.line_segment([pt(5.5, 13.2), pt(10.5, 13.2)], stroke);
            painter.line_segment([pt(8.0, 11.2), pt(8.0, 13.2)], stroke);
            painter.line_segment([pt(4.8, 7.1), pt(6.8, 7.1)], stroke);
            painter.line_segment([pt(9.2, 7.1), pt(11.2, 7.1)], stroke);
        }
        FluentIcon::Diagnostics => {
            painter.add(Shape::line(
                vec![
                    pt(1.8, 8.6),
                    pt(4.5, 8.6),
                    pt(6.2, 4.0),
                    pt(8.8, 12.0),
                    pt(10.8, 8.6),
                    pt(14.2, 8.6),
                ],
                stroke,
            ));
        }
        FluentIcon::Settings => {
            painter.circle_stroke(pt(8.0, 8.0), 2.5 * s, stroke);
            let rays = [
                (8.0, 2.0, 8.0, 3.9),
                (8.0, 12.1, 8.0, 14.0),
                (2.0, 8.0, 3.9, 8.0),
                (12.1, 8.0, 14.0, 8.0),
                (3.8, 3.8, 5.1, 5.1),
                (10.9, 10.9, 12.2, 12.2),
                (12.2, 3.8, 10.9, 5.1),
                (5.1, 10.9, 3.8, 12.2),
            ];
            for (x1, y1, x2, y2) in rays {
                painter.line_segment([pt(x1, y1), pt(x2, y2)], stroke);
            }
        }
        FluentIcon::GlobeIp => {
            painter.circle_stroke(pt(8.0, 8.0), 5.6 * s, stroke);
            painter.line_segment([pt(2.6, 8.0), pt(13.4, 8.0)], stroke);
            painter.line_segment([pt(8.0, 2.5), pt(8.0, 13.5)], stroke);
            painter.line_segment([pt(3.8, 5.2), pt(12.2, 5.2)], Stroke::new(1.0_f32 * s, color));
            painter.line_segment([pt(3.8, 10.8), pt(12.2, 10.8)], Stroke::new(1.0_f32 * s, color));
        }
        FluentIcon::DnsServer => {
            let rad = CornerRadius::same((1.5 * s).round().max(1.0) as u8);
            painter.rect_stroke(r(2.2, 2.6, 11.6, 4.4), rad, stroke, StrokeKind::Inside);
            painter.rect_stroke(r(2.2, 9.0, 11.6, 4.4), rad, stroke, StrokeKind::Inside);
            painter.circle_filled(pt(4.8, 4.8), 0.9 * s, color);
            painter.circle_filled(pt(4.8, 11.2), 0.9 * s, color);
            painter.line_segment([pt(7.2, 4.8), pt(11.6, 4.8)], stroke);
            painter.line_segment([pt(7.2, 11.2), pt(11.6, 11.2)], stroke);
        }
        FluentIcon::Shield => {
            painter.add(Shape::closed_line(
                vec![
                    pt(8.0, 2.0),
                    pt(13.0, 4.0),
                    pt(13.0, 7.8),
                    pt(11.5, 11.4),
                    pt(8.0, 13.8),
                    pt(4.5, 11.4),
                    pt(3.0, 7.8),
                    pt(3.0, 4.0),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(5.8, 8.0), pt(7.4, 9.6), pt(10.4, 6.4)],
                stroke,
            ));
        }
        FluentIcon::Terminal => {
            painter.rect_stroke(
                r(2.0, 2.8, 12.0, 10.4),
                CornerRadius::same((1.8 * s).round().max(1.0) as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.add(Shape::line(
                vec![pt(4.6, 6.0), pt(7.0, 8.0), pt(4.6, 10.0)],
                stroke,
            ));
            painter.line_segment([pt(8.3, 10.0), pt(11.4, 10.0)], stroke);
        }
        FluentIcon::ChevronDown => {
            painter.add(Shape::line(
                vec![pt(4.0, 6.0), pt(8.0, 10.0), pt(12.0, 6.0)],
                stroke,
            ));
        }
        FluentIcon::ChevronUp => {
            painter.add(Shape::line(
                vec![pt(4.0, 10.0), pt(8.0, 6.0), pt(12.0, 10.0)],
                stroke,
            ));
        }
        FluentIcon::Refresh => {
            painter.add(Shape::line(
                vec![
                    pt(12.6, 6.0),
                    pt(11.6, 3.8),
                    pt(9.3, 2.8),
                    pt(6.4, 3.0),
                    pt(4.0, 4.8),
                    pt(3.0, 7.5),
                    pt(3.6, 10.4),
                    pt(5.6, 12.4),
                    pt(8.4, 13.0),
                    pt(11.2, 12.0),
                    pt(12.6, 9.8),
                ],
                stroke,
            ));
            painter.add(Shape::line(
                vec![pt(12.8, 2.8), pt(12.8, 6.0), pt(9.8, 6.0)],
                stroke,
            ));
        }
        FluentIcon::Plus => {
            painter.line_segment([pt(8.0, 3.2), pt(8.0, 12.8)], stroke);
            painter.line_segment([pt(3.2, 8.0), pt(12.8, 8.0)], stroke);
        }
        FluentIcon::Copy => {
            let rad = CornerRadius::same((1.4 * s).round().max(1.0) as u8);
            painter.rect_stroke(r(5.6, 5.6, 7.6, 7.6), rad, stroke, StrokeKind::Inside);
            painter.add(Shape::line(
                vec![
                    pt(10.6, 5.6),
                    pt(10.6, 3.2),
                    pt(3.0, 3.2),
                    pt(3.0, 10.6),
                    pt(5.6, 10.6),
                ],
                stroke,
            ));
        }
        FluentIcon::Check => {
            painter.circle_stroke(pt(8.0, 8.0), 5.6 * s, stroke);
            painter.add(Shape::line(
                vec![pt(5.2, 8.2), pt(7.2, 10.2), pt(11.0, 6.0)],
                stroke,
            ));
        }
        FluentIcon::Warning => {
            painter.add(Shape::closed_line(
                vec![pt(8.0, 2.2), pt(13.8, 13.2), pt(2.2, 13.2)],
                stroke,
            ));
            painter.line_segment([pt(8.0, 6.0), pt(8.0, 9.5)], stroke);
            painter.circle_filled(pt(8.0, 11.4), 0.85 * s, color);
        }
        FluentIcon::Error => {
            painter.circle_stroke(pt(8.0, 8.0), 5.6 * s, stroke);
            painter.line_segment([pt(5.6, 5.6), pt(10.4, 10.4)], stroke);
            painter.line_segment([pt(10.4, 5.6), pt(5.6, 10.4)], stroke);
        }
        FluentIcon::Info => {
            painter.circle_stroke(pt(8.0, 8.0), 5.6 * s, stroke);
            painter.circle_filled(pt(8.0, 5.3), 0.85 * s, color);
            painter.line_segment([pt(8.0, 7.2), pt(8.0, 11.2)], stroke);
        }
    }
}
