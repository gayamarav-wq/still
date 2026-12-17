#![windows_subsystem = "windows"]
mod design;
mod media;
use design::{MINT, control};
use eframe::egui::*;
use media::{Photo, Worker};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
fn dark_caption(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const i32, size: u32) -> i32;
    }
    if let Ok(handle) = cc.window_handle()
        && let RawWindowHandle::Win32(win) = handle.as_raw()
    {
        // DWM copies the BOOL during this call. Older Windows 10 builds use index 19.
        unsafe {
            if DwmSetWindowAttribute(win.hwnd.get(), 20, &1, 4) < 0 {
                DwmSetWindowAttribute(win.hwnd.get(), 19, &1, 4);
            }
        }
    }
}
fn main() -> eframe::Result {
    let start = Instant::now();
    let options = eframe::NativeOptions {
        centered: true,
        viewport: ViewportBuilder::default()
            .with_decorations(false)
            .with_icon(design::icon())
            .with_inner_size([960., 610.])
            .with_min_inner_size([560., 340.]),
        ..Default::default()
    };
    eframe::run_native(
        "Still",
        options,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            ctx.set_theme(ThemePreference::Dark);
            dark_caption(cc);
            let mut style = Visuals::dark();
            style.panel_fill = Color32::from_rgb(29, 30, 33);
            style.override_text_color = Some(Color32::from_gray(231));
            style.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            style.widgets.hovered.weak_bg_fill = Color32::from_gray(62);
            style.widgets.hovered.bg_stroke = Stroke::new(1., Color32::from_rgb(145, 202, 240));
            ctx.set_visuals_of(Theme::Dark, style);
            let mut app = Viewer {
                worker: Worker::new(ctx.clone()),
                path: None,
                files: vec![],
                photo: None,
                texture: None,
                error: None,
                index: 0,
                next: start,
                zoom: 1.,
                fit: true,
                pan: Vec2::ZERO,
                turns: 0,
                details: false,
                full: false,
                active: start,
                toolbar_keyboard: false,
            };
            if let Some(path) = std::env::args_os().nth(1) {
                app.load(path.into(), true)
            }
            Ok(Box::new(app))
        }),
    )
}
struct Viewer {
    worker: Worker,
    path: Option<PathBuf>,
    files: Vec<PathBuf>,
    photo: Option<Photo>,
    texture: Option<TextureHandle>,
    error: Option<String>,
    index: usize,
    next: Instant,
    zoom: f32,
    fit: bool,
    pan: Vec2,
    turns: u8,
    details: bool,
    full: bool,
    active: Instant,
    toolbar_keyboard: bool,
}
impl Viewer {
    fn load(&mut self, path: PathBuf, scan: bool) {
        let path = std::path::absolute(&path).unwrap_or(path);
        if scan {
            self.files.clear()
        }
        self.worker.request(path.clone(), scan);
        self.path = Some(path);
        self.photo = None;
        self.texture = None;
        self.error = None;
        self.index = 0;
        self.fit = true;
        self.turns = 0;
        self.pan = Vec2::ZERO;
    }
    fn pick(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", media::EXT)
            .pick_file()
        {
            self.load(path, true)
        }
    }
    fn position(&self) -> Option<usize> {
        self.files
            .iter()
            .position(|f| Some(f) == self.path.as_ref())
    }
    fn step(&mut self, delta: isize) {
        if let Some(i) = self.position() {
            let n = self.files.len();
            self.load(
                self.files[(i as isize + delta).rem_euclid(n as isize) as usize].clone(),
                false,
            )
        }
    }
    fn fullscreen(&mut self, ctx: &Context) {
        self.full = !self.full;
        self.active = Instant::now();
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.full));
    }
    fn actual(&mut self) {
        self.fit = false;
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }
    fn scale(&mut self, ratio: f32, point: Vec2) {
        self.fit = false;
        let z = (self.zoom * ratio).clamp(0.001, 64.);
        self.pan = point + (self.pan - point) * (z / self.zoom);
        self.zoom = z;
    }
    fn header(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        Panel::top("header").exact_size(48.).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                if control(ui, "Open", "Open image  (Ctrl+O)") {
                    self.pick()
                }
                if let Some(i) = self.position() {
                    ui.label(
                        RichText::new(format!("{}  /  {}", i + 1, self.files.len()))
                            .color(Color32::from_gray(164))
                            .size(12.),
                    );
                }
                let right = if self.full { 44. } else { 170. };
                let (rect, r) = ui.allocate_exact_size(
                    vec2((ui.available_width() - right).max(20.), 34.),
                    Sense::click_and_drag(),
                );
                if !self.full {
                    if r.double_clicked() {
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!max))
                    } else if r.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                    }
                }
                let center = ui.max_rect().center();
                let width = 2.
                    * (center.x - rect.left())
                        .min(rect.right() - center.x)
                        .max(0.);
                let title = if self.path.is_some() {
                    self.name()
                } else {
                    "Still".into()
                };
                let galley = ui.painter().layout_no_wrap(
                    title,
                    FontId::proportional(14.),
                    Color32::from_gray(232),
                );
                ui.painter()
                    .with_clip_rect(Rect::from_center_size(center, vec2(width, 30.)))
                    .galley(center - galley.size() / 2., galley, Color32::WHITE);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !self.full {
                        ui.scope(|ui| {
                            ui.visuals_mut().widgets.hovered.weak_bg_fill =
                                Color32::from_rgb(182, 45, 57);
                            if control(ui, "×", "Close") {
                                ctx.send_viewport_cmd(ViewportCommand::Close)
                            }
                        });
                        let action = if max { "Restore" } else { "Maximize" };
                        if control(ui, action, action) {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max))
                        }
                        if control(ui, "Minimize", "Minimize") {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true))
                        }
                        ui.separator();
                    }
                    let more = ui
                        .add(Button::new("•••").min_size(vec2(36., 32.)))
                        .on_hover_text("More options");
                    more.widget_info(|| WidgetInfo::labeled(Role::Button, true, "More options"));
                    Popup::from_toggle_button_response(&more)
                        .frame(design::surface(13))
                        .align(RectAlign::BOTTOM_END)
                        .show(|ui| {
                            ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                                ui.set_width(210.);
                                ui.spacing_mut().interact_size.y = 34.;
                                if ui
                                    .selectable_label(self.details, "   Image details")
                                    .clicked()
                                {
                                    self.details = !self.details;
                                    ui.close();
                                }
                                ui.separator();
                                for (name, key) in [
                                    ("Fit to window", "Ctrl+0"),
                                    ("Actual size", "Ctrl+1"),
                                    (
                                        if self.full {
                                            "Exit fullscreen"
                                        } else {
                                            "Fullscreen"
                                        },
                                        "F11",
                                    ),
                                ] {
                                    let row = ui.button(format!("   {name}"));
                                    ui.painter().text(
                                        row.rect.right_center() - vec2(10., 0.),
                                        Align2::RIGHT_CENTER,
                                        key,
                                        FontId::proportional(12.),
                                        Color32::from_gray(164),
                                    );
                                    if row.clicked() {
                                        match key {
                                            "Ctrl+0" => self.fit = true,
                                            "Ctrl+1" => self.actual(),
                                            _ => self.fullscreen(&ctx),
                                        }
                                        ui.close();
                                    }
                                }
                            });
                        });
                });
            });
        });
        if self.details && self.path.is_some() {
            Panel::right("details")
                .exact_size(248.)
                .frame(
                    Frame::new()
                        .fill(Color32::from_rgb(24, 25, 28))
                        .inner_margin(14),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Image details").size(17.).strong());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if control(ui, "×", "Close details") {
                                self.details = false
                            }
                        });
                    });
                    ui.add_space(14.);
                    ui.add(
                        Label::new(RichText::new(self.name()).size(14.))
                            .truncate()
                            .show_tooltip_when_elided(true),
                    );
                    ui.add_space(12.);
                    if let Some(p) = &self.photo {
                        let [w, h] = p.frames[0].0.resolution();
                        let size = if p.bytes >= 1048576 {
                            format!("{:.2} MiB", p.bytes as f64 / 1048576.)
                        } else {
                            format!("{:.1} KiB", p.bytes as f64 / 1024.)
                        };
                        design::surface(12)
                            .shadow(Shadow::NONE)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                for (label, value) in [
                                    ("Dimensions", format!("{w} × {h} px")),
                                    ("File size", size),
                                    ("Format", p.format.clone()),
                                ] {
                                    if label != "Dimensions" {
                                        ui.separator();
                                    }
                                    ui.horizontal(|ui| {
                                        ui.set_height(30.);
                                        ui.label(
                                            RichText::new(label).color(Color32::from_gray(163)),
                                        );
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(RichText::new(value).color(
                                                    if label == "Format" {
                                                        MINT
                                                    } else {
                                                        Color32::WHITE
                                                    },
                                                ));
                                            },
                                        );
                                    });
                                }
                            });
                    }
                });
        }
    }
    fn toolbar(&mut self, ctx: &Context, canvas: Rect) {
        if self.path.is_none() {
            return;
        }
        let nav = self.files.len() > 1;
        let inner_width = if nav { 338. } else { 262. };
        let anchor = canvas.center_bottom() - vec2(0., 20.);
        // The frame adds 7 points of padding and a 1-point border on each side.
        let hit_area = Rect::from_center_size(anchor - vec2(0., 25.), vec2(inner_width + 16., 50.));
        let hovered = ctx
            .pointer_hover_pos()
            .is_some_and(|pos| hit_area.contains(pos));
        let visible = hovered || self.toolbar_keyboard;
        let alpha = ctx.animate_bool_with_time(Id::unique("toolbar fade"), visible, 0.18);
        if alpha <= 0. {
            return;
        }
        Area::new(Id::unique("tools"))
            .order(Order::Foreground)
            .movable(false)
            .pivot(Align2::CENTER_BOTTOM)
            .interactable(visible)
            .fixed_pos(anchor)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                design::surface(19).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_height(34.);
                        ui.spacing_mut().item_spacing.x = 4.;
                        ui.set_min_width(inner_width);
                        if nav && control(ui, "←", "Previous image  (Left)") {
                            self.step(-1)
                        }
                        if self.photo.is_some() {
                            if control(ui, "Fit", "Fit to window  (Ctrl+0)") {
                                self.fit = true
                            }
                            if control(ui, "−", "Zoom out") {
                                self.scale(0.8, Vec2::ZERO)
                            }
                            if control(
                                ui,
                                &format!("{:.0}%", self.zoom * 100.),
                                "Actual size  (Ctrl+1)",
                            ) {
                                self.actual()
                            }
                            if control(ui, "+", "Zoom in") {
                                self.scale(1.25, Vec2::ZERO)
                            }
                            ui.separator();
                            if control(ui, "Rotate", "Rotate clockwise") {
                                self.turns = (self.turns + 1) % 4;
                                self.pan = Vec2::ZERO;
                            }
                            if control(
                                ui,
                                if self.full { "Exit" } else { "Fullscreen" },
                                "Toggle fullscreen  (F11)",
                            ) {
                                self.fullscreen(ui.ctx())
                            }
                        }
                        if nav && control(ui, "→", "Next image  (Right)") {
                            self.step(1)
                        }
                    });
                });
            });
    }
    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
    fn canvas(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let Some(photo) = self.photo.as_ref() else {
            ui.vertical_centered(|ui| {
                ui.add_space((rect.height() / 2. - 36.).max(0.));
                if let Some(e) = &self.error {
                    ui.heading("Couldn’t open this image");
                    ui.add_space(4.);
                    ui.add(Label::new(RichText::new(e).color(Color32::from_gray(172))).truncate());
                    ui.add_space(14.);
                } else if self.path.is_some() {
                    ui.spinner();
                    return;
                }
                if ui
                    .add(
                        Button::new(
                            RichText::new("Open image")
                                .color(Color32::from_gray(15))
                                .size(15.),
                        )
                        .corner_radius(9.)
                        .fill(MINT)
                        .min_size(vec2(130., 38.)),
                    )
                    .clicked()
                {
                    self.pick()
                }
                ui.add_space(6.);
                ui.label(RichText::new("or drop an image here").color(Color32::from_gray(154)));
            });
            return;
        };
        let now = Instant::now();
        if self.texture.is_none() || (photo.frames.len() > 1 && now >= self.next) {
            if self.texture.is_some() {
                self.index = (self.index + 1) % photo.frames.len()
            }
            let (image, delay) = &photo.frames[self.index];
            self.next = now + *delay;
            self.texture = Some(ui.ctx().load_texture(
                "image",
                image.clone(),
                TextureOptions::LINEAR,
            ));
        }
        if photo.frames.len() > 1 {
            ui.ctx()
                .request_repaint_after(self.next.saturating_duration_since(now))
        }
        let pixels = self.texture.as_ref().unwrap().resolution_vec2() / ui.ctx().pixels_per_point();
        let bounds = if self.turns % 2 == 1 {
            vec2(pixels.y, pixels.x)
        } else {
            pixels
        };
        if self.fit {
            let fitted = (rect.size() / bounds).min_elem();
            if self.zoom != fitted {
                ui.ctx().request_repaint();
            }
            self.zoom = fitted;
            self.pan = Vec2::ZERO
        }
        let r = ui.allocate_rect(rect, Sense::drag());
        if r.hovered() {
            let delta = ui.input(|i| i.smooth_scroll_delta().y);
            if delta != 0. {
                ui.ctx().request_repaint();
                self.scale(
                    (delta * 0.004).exp(),
                    r.hover_pos().unwrap_or(rect.center()) - rect.center(),
                )
            }
        }
        let limit = ((bounds * self.zoom - rect.size()) * 0.5).max(Vec2::ZERO);
        self.pan = (self.pan + r.drag_delta()).clamp(-limit, limit);
        if limit != Vec2::ZERO {
            r.on_hover_cursor(CursorIcon::Grab)
                .on_hover_and_drag_cursor(CursorIcon::Grabbing);
        }
        let center = rect.center() + self.pan;
        let mut mesh = Mesh::with_texture(self.texture.as_ref().unwrap().id());
        mesh.add_rect_with_uv(
            Rect::from_center_size(center, pixels * self.zoom),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        mesh.rotate(
            emath::Rot2::from_angle(self.turns as f32 * std::f32::consts::FRAC_PI_2),
            center,
        );
        ui.painter().add(mesh);
    }
}
impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.input(|i| {
            for event in &i.events {
                match event {
                    Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        ..
                    } => self.toolbar_keyboard = true,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                    | Event::PointerMoved(_)
                    | Event::PointerGone
                    | Event::PointerButton { .. } => {
                        self.toolbar_keyboard = false;
                    }
                    _ => {}
                }
            }
            if i.events.iter().any(|event| {
                matches!(
                    event,
                    Event::PointerMoved(_)
                        | Event::PointerButton { .. }
                        | Event::Key { .. }
                        | Event::MouseWheel { .. }
                )
            }) {
                self.active = Instant::now()
            }
            if let Some(path) = i.raw.dropped_files.first().map(|d| d.path().to_owned()) {
                self.load(path, true)
            }
            if i.key_pressed(Key::ArrowLeft) {
                self.step(-1)
            }
            if i.key_pressed(Key::ArrowRight) {
                self.step(1)
            }
            if i.modifiers.ctrl {
                if i.key_pressed(Key::Num0) {
                    self.fit = true
                }
                if i.key_pressed(Key::Num1) {
                    self.actual()
                }
            }
        });
        let (result, files) = self.worker.take();
        if let Some(files) = files {
            self.files = files
        }
        if let Some(result) = result {
            let max = ctx.input(|i| i.max_texture_side);
            match result {
                Ok(p) if p.frames[0].0.resolution().into_iter().max().unwrap() <= max => {
                    self.photo = Some(p)
                }
                Ok(_) => {
                    self.error = Some(format!("Graphics device limit is {max} pixels per side"))
                }
                Err(e) => {
                    self.error = Some(if e.contains("viewing limits") {
                        e
                    } else {
                        "The file may be damaged or use an unsupported format.".into()
                    })
                }
            }
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::O)) {
            self.pick()
        }
        if ctx.input(|i| i.key_pressed(Key::F11) || self.full && i.key_pressed(Key::Escape)) {
            self.fullscreen(&ctx)
        }
        let timeout = Duration::from_secs(3).saturating_sub(self.active.elapsed());
        if !timeout.is_zero() {
            ctx.request_repaint_after(timeout);
        }
        let visible =
            !timeout.is_zero() || Popup::is_any_open(&ctx) || ctx.input(|i| i.pointer.any_down());
        if !self.full || visible {
            self.header(ui)
        }
        let canvas = ui.available_rect_before_wrap();
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(13, 14, 16)))
            .show(ui, |ui| self.canvas(ui));
        self.toolbar(&ctx, canvas);
        if !self.full && !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            design::resize(&ctx)
        }
    }
}
