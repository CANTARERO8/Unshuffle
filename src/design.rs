use eframe::egui::{self, *};

pub const PAPER: Color32 = Color32::from_rgb(250, 248, 241);
pub const INK: Color32 = Color32::from_rgb(20, 47, 45);
pub const TEAL: Color32 = Color32::from_rgb(16, 73, 66);
pub const RUST: Color32 = Color32::from_rgb(162, 57, 21);
pub const MUTED: Color32 = Color32::from_rgb(81, 100, 94);
pub const RULE: Color32 = Color32::from_rgb(208, 212, 201);
pub const PEACH: Color32 = Color32::from_rgb(248, 226, 212);
pub const MINT: Color32 = Color32::from_rgb(221, 235, 226);

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Language {
    #[default]
    Es,
    En,
}

impl Language {
    pub fn t<'a>(self, es: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Es => es,
            Self::En => en,
        }
    }
}

pub fn icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/unshuffle.png")).unwrap()
}

pub fn configure(ctx: &Context) -> TextureHandle {
    ctx.set_theme(ThemePreference::Light);
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        (
            "sans",
            &include_bytes!("../assets/fonts/SourceSans3-Regular.ttf")[..],
        ),
        (
            "medium",
            &include_bytes!("../assets/fonts/SourceSans3-Semibold.ttf")[..],
        ),
        (
            "book",
            &include_bytes!("../assets/fonts/SourceSerif4-Regular.ttf")[..],
        ),
        (
            "brand",
            &include_bytes!("../assets/fonts/SourceSerif4-Semibold.ttf")[..],
        ),
        (
            "italic",
            &include_bytes!("../assets/fonts/SourceSerif4-It.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        let mut family = fonts.families[&FontFamily::Proportional].clone();
        family.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "sans".into());
    ctx.set_fonts(fonts);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = vec2(0., 0.);
        style.spacing.interact_size.y = 34.;
        style.spacing.button_padding = vec2(10., 6.);
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(17.));
        style.text_styles.insert(TextStyle::Button, medium(17.));
        let visuals = &mut style.visuals;
        visuals.panel_fill = PAPER;
        visuals.window_fill = PAPER;
        visuals.override_text_color = Some(INK);
        visuals.selection.bg_fill = MINT;
        visuals.selection.stroke = Stroke::new(1., TEAL);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(237, 237, 227);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1., RULE);
        visuals.widgets.hovered.weak_bg_fill = MINT;
        visuals.widgets.active.weak_bg_fill = MINT;
        visuals.window_corner_radius = CornerRadius::same(4);
    });
    let logo = icon();
    ctx.load_texture(
        "Unshuffle",
        ColorImage::from_rgba_unmultiplied([256, 256], &logo.rgba),
        TextureOptions::LINEAR,
    )
}

fn named(name: &str, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(name.into()))
}
pub fn medium(size: f32) -> FontId {
    named("medium", size)
}
pub fn book(size: f32) -> FontId {
    named("book", size)
}

pub fn line(ui: &Ui, from: Pos2, to: Pos2, color: Color32, width: f32) {
    ui.painter()
        .line_segment([from, to], Stroke::new(width, color));
}
pub fn strip(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_space(vec2(ui.available_width(), height)).1
}
pub fn left(r: Rect, width: f32) -> Rect {
    Rect::from_min_size(r.min, vec2(width, r.height()))
}
pub fn right(r: Rect, width: f32) -> Rect {
    Rect::from_min_size(r.right_top() - vec2(width, 0.), vec2(width, r.height()))
}

pub fn label(ui: &Ui, r: Rect, text: &str, font: FontId, ink: Color32, align: Align2) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.replace(['\n', '\r', '\t'], " "), font, ink);
    job.wrap.max_width = r.width().max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let pos = align.align_size_within_rect(galley.size(), r).min;
    ui.painter().with_clip_rect(r).galley(pos, galley, ink);
}

pub fn body(ui: &mut Ui, text: &str, ink: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(17.).color(ink)).wrap());
}

pub fn title(ui: &mut Ui, main: &str, accent: &str) {
    let size = (ui.available_width() * 0.054).clamp(34., 51.);
    let mut job = egui::text::LayoutJob::default();
    job.append(main, 0., TextFormat::simple(book(size), INK));
    job.append(accent, 0., TextFormat::simple(named("italic", size), RUST));
    ui.add(egui::Label::new(job).wrap());
}

pub fn brand(ui: &Ui, r: Rect, logo: &TextureHandle) {
    let rect = Rect::from_center_size(r.left_center() + vec2(20., 0.), Vec2::splat(42.));
    ui.painter().image(
        logo.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    let name = ui.painter().text(
        r.left_center() + vec2(51., -1.),
        Align2::LEFT_CENTER,
        "Unshuffle",
        named("brand", 30.),
        INK,
    );
    ui.painter().text(
        name.right_center() + vec2(6., 0.),
        Align2::LEFT_CENTER,
        "Rows",
        named("italic", 30.),
        RUST,
    );
}

pub fn control(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    name: &str,
) -> Response {
    let response = ui
        .interact(rect, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), name));
    // Some actions change the toolbar or table after they have been painted.
    if response.clicked() {
        ui.ctx().request_repaint();
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.),
            3,
            Stroke::new(2., TEAL),
            StrokeKind::Outside,
        );
    }
    response
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Main,
    Quiet,
    Link,
}

pub fn open_files(ui: &Ui, area: Rect, lang: Language) -> bool {
    let caption = lang.t("Abrir archivos…", "Open files…");
    let rect = Rect::from_center_size(area.center(), vec2(area.width(), 46.));
    let response = control(ui, rect, "open", caption);
    let ink = if response.hovered() { RUST } else { TEAL };
    let text = ui.painter().text(
        rect.right_center() - vec2(6., 0.),
        Align2::RIGHT_CENTER,
        caption,
        medium(17.),
        ink,
    );
    let p = text.left_center() - vec2(31., 0.);
    ui.painter().add(Shape::closed_line(
        vec![
            p + vec2(0., -8.),
            p + vec2(7., -8.),
            p + vec2(10., -5.),
            p + vec2(20., -5.),
            p + vec2(20., 7.),
            p + vec2(0., 7.),
        ],
        Stroke::new(1.6, ink),
    ));
    line(ui, p + vec2(0., -2.), p + vec2(20., -2.), ink, 1.3);
    response.clicked()
}

pub fn button(ui: &Ui, r: Rect, text: &str, kind: Action) -> bool {
    let r = Rect::from_center_size(r.center(), vec2(r.width(), r.height().min(46.)));
    let response = control(ui, r, text, text);
    let hovered = response.hovered();
    let (fill, ink) = match kind {
        Action::Main => (if hovered { INK } else { TEAL }, Color32::WHITE),
        Action::Quiet => (if hovered { MINT } else { Color32::TRANSPARENT }, TEAL),
        Action::Link => (Color32::TRANSPARENT, if hovered { RUST } else { TEAL }),
    };
    ui.painter().rect_filled(r, 4, fill);
    if kind == Action::Quiet {
        ui.painter()
            .rect_stroke(r, 4, Stroke::new(1., TEAL), StrokeKind::Inside);
    }
    let text_rect = ui
        .painter()
        .text(r.center(), Align2::CENTER_CENTER, text, medium(17.), ink);
    if kind == Action::Link && hovered {
        line(
            ui,
            text_rect.left_bottom(),
            text_rect.right_bottom(),
            ink,
            1.,
        );
    }
    response.clicked()
}
