use eframe::egui::*;
pub const MINT: Color32 = Color32::from_rgb(152, 226, 206);
pub fn icon() -> IconData {
    let mut rgba = Vec::new();
    for y in 0i32..64 {
        for x in 0i32..64 {
            let corner = ((x - 32).abs() - 17).max(0).pow(2) + ((y - 32).abs() - 17).max(0).pow(2);
            let color = if corner > 210 {
                Color32::TRANSPARENT
            } else if (x - 44).pow(2) + (y - 18).pow(2) < 39 {
                Color32::WHITE
            } else if y > 32 + (x - 19).abs() {
                MINT
            } else if y > 27 + (x - 47).abs() {
                Color32::from_rgb(62, 157, 155)
            } else {
                Color32::from_rgb(29, 48, 59)
            };
            rgba.extend(color.to_array());
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
pub fn control(ui: &mut Ui, text: &str, label: &str) -> bool {
    let number = text.ends_with('%');
    let open = text == "Open";
    let width = if number {
        62.
    } else if open {
        82.
    } else {
        34.
    };
    let r = ui
        .add(Button::new("").min_size(vec2(width, 32.)).corner_radius(7.))
        .on_hover_text(label);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let p = ui.painter();
    if r.has_focus() {
        p.rect_stroke(r.rect, 7., Stroke::new(1.5, MINT), StrokeKind::Inside);
    }
    let center = r.rect.center();
    let color = if r.hovered() || r.has_focus() {
        MINT
    } else {
        Color32::from_gray(229)
    };
    let stroke = Stroke::new(1.55, color);
    let point = |x: f32, y: f32| center + vec2(x, y);
    let line = |a, b| {
        p.line_segment([a, b], stroke);
    };
    match text {
        "Maximize" | "Restore" => {
            if text == "Restore" {
                line(point(-3., -7.), point(7., -7.));
                line(point(7., -7.), point(7., 3.));
            }
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::splat(10.)),
                1.,
                Stroke::new(1.2, color),
                StrokeKind::Inside,
            );
        }
        "Minimize" => line(point(-5., 0.), point(5., 0.)),
        "←" | "→" => {
            let s = if text == "←" { 1. } else { -1. };
            for y in [-6., 6.] {
                line(point(-3. * s, 0.), point(3. * s, y))
            }
        }
        "−" | "+" => {
            line(point(-6., 0.), point(6., 0.));
            if text == "+" {
                line(point(0., -6.), point(0., 6.))
            }
        }
        "×" => {
            for x in [-5., 5.] {
                line(point(x, -5.), point(-x, 5.))
            }
        }
        "Fit" | "Fullscreen" | "Exit" => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let corner = if text == "Exit" { 3. } else { 8. };
                    line(point(x * corner, y * 3.), point(x * corner, y * 8.));
                    line(point(x * 3., y * corner), point(x * 8., y * corner));
                }
            }
            if text == "Fit" {
                p.rect_stroke(
                    Rect::from_center_size(center, vec2(10., 7.)),
                    1.,
                    stroke,
                    StrokeKind::Inside,
                );
            }
        }
        "Rotate" => {
            let arc = (0..=30)
                .map(|i| {
                    let a = 0.1 + i as f32 * 0.18;
                    point(7. * a.cos(), 7. * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, stroke));
            line(point(5., -5.), point(5., -10.));
            line(point(5., -5.), point(0., -5.));
        }
        "Open" => {
            p.rect_stroke(
                Rect::from_center_size(point(-22., 1.), vec2(16., 11.)),
                2.,
                stroke,
                StrokeKind::Inside,
            );
            line(point(-29., -5.), point(-29., -7.));
            line(point(-29., -7.), point(-23., -7.));
            line(point(-23., -7.), point(-21., -5.));
            p.text(
                point(10., 0.),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(14.),
                color,
            );
        }
        _ => {
            p.text(
                center,
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(14.),
                color,
            );
        }
    }
    r.clicked()
}

pub fn surface(radius: u8) -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(35, 37, 41, 249))
        .stroke(Stroke::new(1., Color32::from_white_alpha(36)))
        .corner_radius(radius)
        .inner_margin(7)
        .shadow(Shadow {
            offset: [0, 5],
            blur: 18,
            spread: 1,
            color: Color32::from_black_alpha(96),
        })
}
pub fn resize(ctx: &Context) {
    use ResizeDirection::*;
    let Some(pos) = ctx.pointer_hover_pos() else {
        return;
    };
    let rect = ctx.content_rect();
    let dir = match (
        pos.x < rect.left() + 5.,
        pos.x > rect.right() - 5.,
        pos.y < rect.top() + 5.,
        pos.y > rect.bottom() - 5.,
    ) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => SouthWest,
        (_, true, true, _) => NorthEast,
        (_, true, _, true) => SouthEast,
        (true, _, _, _) => West,
        (_, true, _, _) => East,
        (_, _, true, _) => North,
        (_, _, _, true) => South,
        _ => return,
    };
    ctx.set_cursor_icon(match dir {
        North | South => CursorIcon::ResizeVertical,
        East | West => CursorIcon::ResizeHorizontal,
        NorthWest | SouthEast => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}
