#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod design;
mod review;
mod session;
mod setup;

use design::*;
use eframe::egui::{self, *};
use session::{Book, Session};
use setup::{ActionRequest, Setup};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

fn main() -> eframe::Result {
    let viewport = ViewportBuilder::default()
        .with_title("Unshuffle Rows")
        .with_app_id("unshuffle-rows")
        .with_inner_size([1180., 704.])
        .with_clamp_size_to_monitor_size(true)
        .with_min_inner_size([810., 560.])
        .with_drag_and_drop(true)
        .with_icon(icon());
    eframe::run_native(
        "Unshuffle Rows",
        eframe::NativeOptions {
            viewport,
            centered: true,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(Desktop::new(&cc.egui_ctx)))),
    )
}

enum Finished {
    Loaded(Vec<(usize, Book)>),
    Compared(Session),
    Saved(PathBuf),
}

struct Desktop {
    logo: TextureHandle,
    lang: Language,
    setup: Option<Setup>,
    session: Session,
    pending: Option<Receiver<Result<Finished, String>>>,
    error: Option<String>,
    saved: Option<PathBuf>,
}

impl Desktop {
    fn new(ctx: &Context) -> Self {
        Self {
            logo: configure(ctx),
            lang: Language::Es,
            session: Session::example(),
            setup: None,
            pending: None,
            error: None,
            saved: None,
        }
    }

    fn worker(
        &mut self,
        ctx: &Context,
        job: impl FnOnce() -> Result<Finished, String> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.error = None;
        self.saved = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }

    fn load(&mut self, ctx: &Context, paths: Vec<(usize, PathBuf)>) {
        let delimiter = self.setup.get_or_insert_default().separator();
        let lang = self.lang;
        self.worker(ctx, move || {
            let mut books = Vec::new();
            for (i, path) in paths {
                let book = Book::open(&path, delimiter).map_err(|e| {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    if lang == Language::En {
                        format!("Unable to open {name}. Use a UTF-8 CSV or a single .xlsx sheet with plain values, no formulas or merged cells.")
                    } else {
                        format!("{name} — {e}")
                    }
                })?;
                books.push((i, book));
            }
            Ok(Finished::Loaded(books))
        });
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
                return;
            }
            Err(TryRecvError::Disconnected) => Err(self
                .lang
                .t("No se completó la operación.", "Operation interrupted.")
                .into()),
        };
        self.pending = None;
        match result {
            Ok(Finished::Loaded(books)) => {
                let form = self.setup.get_or_insert_default();
                for (i, book) in books {
                    form.set_file(i, book);
                }
            }
            Ok(Finished::Compared(data)) => {
                self.session = data;
                self.setup = None;
            }
            Ok(Finished::Saved(path)) => self.saved = Some(path),
            Err(message) => self.error = Some(message),
        }
    }

    fn save(&mut self, ctx: &Context, frame: &eframe::Frame) {
        let Some(decisions) = self
            .session
            .decisions
            .iter()
            .copied()
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let lang = self.lang;
        let inputs = self.session.inputs.clone();
        let name = std::path::Path::new(&inputs.current.label)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let Some(mut path) = rfd::FileDialog::new()
            .set_parent(frame)
            .set_title(lang.t("Guardar copia", "Save a copy"))
            .add_filter("Excel", &["xlsx"])
            .set_file_name(format!("{name}-{}.xlsx", lang.t("corregido", "corrected")))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("xlsx");
        }
        self.worker(ctx, move || {
            inputs.export(&path, &decisions).map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    lang.t(
                        "Ese archivo ya existe. Guarda la copia con otro nombre.",
                        "That file already exists. Choose a new name for the copy.",
                    )
                    .to_owned()
                } else {
                    format!(
                        "{} {e}",
                        lang.t("No se pudo guardar la copia.", "Could not save the copy.")
                    )
                }
            })?;
            Ok(Finished::Saved(path))
        });
    }

    fn toolbar(&mut self, ui: &mut Ui, height: f32) {
        let r = strip(ui, if height < 755. { 68. } else { 80. });
        brand(ui, r, &self.logo);
        for (i, (lang, name)) in [(Language::Es, "ES"), (Language::En, "EN")]
            .into_iter()
            .enumerate()
        {
            let area = right(r, 38.).translate(vec2(-38. * (1 - i) as f32, 0.));
            let a = Rect::from_center_size(area.center(), vec2(36., 36.));
            if control(ui, a, name, name).clicked() {
                self.lang = lang;
                self.error = None;
            }
            let active = lang == self.lang;
            label(
                ui,
                a,
                name,
                medium(15.),
                if active { INK } else { MUTED },
                Align2::CENTER_CENTER,
            );
            if active {
                line(
                    ui,
                    a.left_bottom() + vec2(9., -3.),
                    a.right_bottom() - vec2(9., 3.),
                    RUST,
                    2.,
                );
            }
        }
        let x = r.right() - 95.;
        line(
            ui,
            pos2(x, r.center().y - 11.),
            pos2(x, r.center().y + 11.),
            RULE,
            1.,
        );
        let area = right(r, 154.).translate(vec2(-112., 0.));
        if self.setup.is_none() {
            let edit = if self.session.example {
                "Smart Recovery"
            } else {
                self.lang.t("Editar columnas", "Edit columns")
            };
            if button(
                ui,
                right(r, 145.).translate(vec2(-284., 0.)),
                edit,
                Action::Link,
            ) {
                self.setup = Some(if self.session.example {
                    Setup::smart()
                } else {
                    Setup::from_inputs(&self.session.inputs)
                });
                self.error = None;
                self.saved = None;
            }
            if open_files(ui, area, self.lang) {
                self.setup = Some(Setup::default());
                self.saved = None;
                self.error = None;
            }
        } else if button(
            ui,
            area,
            self.lang.t("Volver a revisión", "Back to review"),
            Action::Link,
        ) {
            self.setup = None;
            self.error = None;
        }
        line(ui, r.left_bottom(), r.right_bottom(), INK, 1.);
    }

    fn page(&mut self, ui: &mut Ui, frame: &eframe::Frame, height: f32) {
        let busy = self.pending.is_some();
        if busy {
            ui.disable();
        }
        self.toolbar(ui, height);
        let lang = self.lang;
        if busy {
            ui.add_space(30.);
            body(
                ui,
                lang.t("Procesando en este equipo…", "Processing on this device…"),
                TEAL,
            );
            return;
        }
        let message_start = ui.cursor().top();
        if let Some(error) = &self.error {
            ui.add_space(12.);
            body(ui, error, RUST);
        }
        if let Some(path) = &self.saved {
            ui.add_space(12.);
            body(
                ui,
                &format!(
                    "{} {}",
                    lang.t("Copia verificada y guardada en", "Verified copy saved to"),
                    path.display()
                ),
                TEAL,
            );
        }
        if let Some(setup) = &mut self.setup {
            match setup.show(ui, lang) {
                Some(ActionRequest::Browse(index)) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_parent(frame)
                        .add_filter("Excel / CSV", &["xlsx", "csv"])
                        .pick_file()
                    {
                        self.load(ui.ctx(), vec![(index, path)]);
                    }
                }
                Some(ActionRequest::Compare(inputs)) => {
                    self.worker(ui.ctx(), move || {
                        Session::analyze(inputs)
                            .map(Finished::Compared)
                            .map_err(|e| setup::explain(e, lang))
                    });
                }
                None => {}
            }
        } else {
            let group = self.session.group;
            let decision = self.session.decisions.get(group).copied();
            let message_height = ui.cursor().top() - message_start;
            if review::show(ui, &mut self.session, lang, height - message_height) {
                self.save(ui.ctx(), frame);
            }
            if self.session.decisions.get(group).copied() != decision {
                self.saved = None;
                self.error = None;
            }
        }
        ui.add_space(16.);
    }
}

impl eframe::App for Desktop {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.poll(ui.ctx());
        if self.pending.is_none() {
            if ui.input(|i| i.key_pressed(Key::Escape))
                && !egui::Popup::is_any_open(ui.ctx())
                && self.error.take().is_none()
            {
                self.setup = None;
            }
            let paths: Vec<_> = ui.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_owned())
                    .collect()
            });
            if paths.len() > 2 {
                self.error = Some(
                    self.lang
                        .t(
                            "Arrastra un máximo de dos archivos.",
                            "Drop at most two files.",
                        )
                        .into(),
                );
            } else if !paths.is_empty() {
                if paths.len() == 1 && self.setup.is_none() {
                    self.setup = Some(Setup::smart());
                }
                let offset = usize::from(
                    paths.len() == 1
                        && self.setup.as_ref().is_some_and(|f| {
                            !f.is_smart() && f.files[0].is_some() && f.files[1].is_none()
                        }),
                );
                self.load(
                    ui.ctx(),
                    paths
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| (i + offset, p))
                        .collect(),
                );
            }
        }
        CentralPanel::default()
            .frame(egui::Frame::NONE.fill(PAPER))
            .show(ui, |ui| {
                let height = ui.available_height();
                ScrollArea::vertical()
                    .id_salt(("page", self.setup.is_some()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width();
                        let margin = ((width - 1160.) / 2.).max((width * 0.047).clamp(24., 64.));
                        let page = ui.available_rect_before_wrap().shrink2(vec2(margin, 0.));
                        ui.scope_builder(UiBuilder::new().max_rect(page), |ui| {
                            self.page(ui, frame, height)
                        });
                    });
            });
    }
}
