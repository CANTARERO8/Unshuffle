use crate::design::*;
use crate::session::{Book, Inputs};
use eframe::egui::{self, *};
use unshuffle_rows::{Blocker, Input};

#[derive(Default)]
pub struct Setup {
    pub files: [Option<Book>; 2],
    pub columns: [Option<usize>; 3],
    pub delimiter: usize,
}

pub enum ActionRequest {
    Browse(usize),
    Compare(Inputs),
}

impl Setup {
    pub fn separator(&self) -> u8 {
        [b',', b';', b'\t'][self.delimiter]
    }

    pub fn set_file(&mut self, index: usize, book: Book) {
        self.files[index] = Some(book);
        self.columns = [None; 3];
    }

    pub fn show(&mut self, ui: &mut Ui, lang: Language) -> Option<ActionRequest> {
        ui.add_space(24.);
        title(
            ui,
            lang.t("Elige ", "Choose "),
            lang.t("dos archivos", "two files"),
        );
        body(ui,lang.t("Compara la tabla actual con una copia anterior de confianza. Los originales quedan intactos.",
            "Compare your current table with a trusted earlier copy. Both originals stay intact."),MUTED);
        ui.add_space(26.);
        let labels = [
            lang.t("Archivo actual", "Current file"),
            lang.t("Referencia", "Reference"),
        ];
        let hints = [
            lang.t(
                "La tabla con los cambios recientes",
                "The table with your latest edits",
            ),
            lang.t(
                "Una copia anterior al incidente",
                "A copy from before the incident",
            ),
        ];
        for i in 0..2 {
            let row = strip(ui, 79.);
            line(
                ui,
                row.left_top(),
                row.right_top(),
                if i == 0 { INK } else { RULE },
                1.,
            );
            label(
                ui,
                left(row, 175.),
                labels[i],
                book(21.),
                INK,
                Align2::LEFT_CENTER,
            );
            let area = row
                .with_min_x(row.left() + 181.)
                .with_max_x(row.right() - 163.);
            let caption = if let Some(loaded) = &self.files[i] {
                let suffix = lang.t("registros", "records");
                let info = format!(
                    "{}  ({:} {suffix})",
                    loaded.label,
                    loaded.sheet.rows().len()
                );
                label(ui, area, &info, medium(17.), TEAL, Align2::LEFT_CENTER);
                lang.t("Cambiar…", "Replace…")
            } else {
                label(
                    ui,
                    area,
                    hints[i],
                    FontId::proportional(16.),
                    MUTED,
                    Align2::LEFT_CENTER,
                );
                lang.t("Seleccionar…", "Select file…")
            };
            let clicked = ui
                .push_id(i, |ui| button(ui, right(row, 140.), caption, Action::Quiet))
                .inner;
            if clicked {
                return Some(ActionRequest::Browse(i));
            }
        }
        let end = strip(ui, 1.);
        line(ui, end.left_top(), end.right_top(), INK, 1.);
        ui.add_space(12.);
        let [Some(current), Some(reference)] = &self.files else {
            body(ui,lang.t("Puedes arrastrar los archivos aquí. Se admite una hoja .xlsx de valores o un CSV en UTF-8.",
                "You can also drop files here. Use a single-sheet, values-only .xlsx or a UTF-8 CSV."),MUTED);
            ui.add_space(12.);
            ui.horizontal(|ui| {
                body(
                    ui,
                    lang.t(
                        "Separador para el próximo CSV",
                        "Delimiter for the next CSV",
                    ),
                    MUTED,
                );
                ui.add_space(14.);
                let options = [
                    lang.t("Coma", "Comma"),
                    lang.t("Punto y coma", "Semicolon"),
                    lang.t("Tabulación", "Tab"),
                ];
                egui::ComboBox::from_id_salt("delimiter")
                    .width(148.)
                    .selected_text(options[self.delimiter])
                    .show_ui(ui, |ui| {
                        for (i, text) in options.iter().enumerate() {
                            if ui.selectable_value(&mut self.delimiter, i, *text).clicked() {
                                ui.close();
                            }
                        }
                    });
            });
            return None;
        };
        let bar = strip(ui, 46.);
        label(
            ui,
            left(bar, 370.),
            lang.t("Identifica las columnas", "Match the columns"),
            book(24.),
            INK,
            Align2::LEFT_CENTER,
        );
        if button(
            ui,
            right(bar, 176.),
            lang.t("Intercambiar archivos", "Swap files"),
            Action::Link,
        ) {
            self.files.swap(0, 1);
            self.columns = [None; 3];
            return None;
        }
        let options: Vec<_> = current
            .sheet
            .headers()
            .iter()
            .enumerate()
            .filter(|(_, h)| reference.sheet.headers().contains(h))
            .collect();
        if options.len() < 3 {
            body(ui,lang.t("Las tablas necesitan tres encabezados en común. Comprueba los nombres y el separador CSV.",
                "The files need three common headers. Check the names and CSV delimiter."), RUST);
            return None;
        }
        let roles = [
            (
                lang.t("Clave única", "Unique key"),
                lang.t(
                    "Identifica cada fila, como Pedido.",
                    "Identifies a row, such as Order.",
                ),
            ),
            (
                lang.t("Columna de control", "Cross-check"),
                lang.t(
                    "Un dato estable, como Destino.",
                    "A stable value, such as City.",
                ),
            ),
            (
                lang.t("Columna a recuperar", "Column to recover"),
                lang.t(
                    "El código de texto que se movió.",
                    "The text code that moved.",
                ),
            ),
        ];
        ui.add_space(8.);
        for (i, (title, hint)) in roles.into_iter().enumerate() {
            let row = strip(ui, 55.);
            line(ui, row.left_top(), row.right_top(), RULE, 1.);
            label(
                ui,
                left(row, 190.),
                title,
                medium(17.),
                INK,
                Align2::LEFT_CENTER,
            );
            let width = (row.width() * 0.27).clamp(180., 295.);
            let middle = row
                .with_min_x(row.left() + 196.)
                .with_max_x(row.right() - width - 15.);
            label(
                ui,
                middle,
                hint,
                FontId::proportional(16.),
                MUTED,
                Align2::LEFT_CENTER,
            );
            let mut selector = ui.new_child(
                UiBuilder::new()
                    .id_salt(("column", i))
                    .max_rect(right(row, width))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let caption = self.columns[i]
                .map(|n| current.sheet.headers()[n].as_str())
                .unwrap_or(lang.t("Elegir columna", "Choose column"));
            let choice = egui::ComboBox::from_id_salt("field")
                .width(width)
                .selected_text(caption)
                .wrap_mode(TextWrapMode::Truncate)
                .show_ui(&mut selector, |ui| {
                    for &(col, name) in &options {
                        let other = self
                            .columns
                            .iter()
                            .enumerate()
                            .position(|(slot, x)| slot != i && *x == Some(col));
                        if ui
                            .selectable_value(&mut self.columns[i], Some(col), name.as_str())
                            .clicked()
                        {
                            if let Some(other) = other {
                                self.columns[other] = None;
                            }
                            ui.close();
                            return true;
                        }
                    }
                    false
                });
            if choice.inner == Some(true) {
                choice.response.request_focus();
            }
        }
        ui.add_space(17.);
        let row = strip(ui, 55.);
        if let [Some(a), Some(b), Some(c)] = self.columns {
            if button(
                ui,
                right(row, 195.),
                lang.t("Comparar archivos", "Compare files"),
                Action::Main,
            ) {
                return Some(ActionRequest::Compare(Inputs {
                    books: [current.clone(), reference.clone()],
                    columns: [a, b, c],
                }));
            }
        } else {
            label(
                ui,
                row,
                lang.t(
                    "Elige tres columnas distintas para comparar.",
                    "Choose three different columns to compare.",
                ),
                FontId::proportional(16.),
                MUTED,
                Align2::RIGHT_CENTER,
            );
        }
        None
    }
}

pub fn explain(error: Blocker, lang: Language) -> String {
    let es = lang == Language::Es;
    let file = |input| match input {
        Input::Current => lang.t("archivo actual", "current file"),
        Input::Reference => lang.t("archivo de referencia", "reference file"),
    };
    match error {
        Blocker::DuplicateKey {
            input,
            key,
            first,
            index,
        } => {
            if es {
                format!(
                    "La clave «{key}» está repetida en el {}. Revisa los registros {} y {}.",
                    file(input),
                    first + 1,
                    index + 1
                )
            } else {
                format!(
                    "Duplicate key “{key}” in the {}. Check records {} and {}.",
                    file(input),
                    first + 1,
                    index + 1
                )
            }
        }
        Blocker::DifferentKeys {
            only_current,
            only_reference,
        } => {
            if es {
                format!(
                    "Las claves no coinciden. Solo en el archivo actual hay {} y solo en la referencia hay {}.",
                    only_current.len(),
                    only_reference.len()
                )
            } else {
                format!(
                    "Keys do not match. {} only in the current file and {} only in the reference.",
                    only_current.len(),
                    only_reference.len()
                )
            }
        }
        Blocker::AnchorMismatch {
            key,
            current,
            reference,
        } => {
            if es {
                format!(
                    "El dato de control para «{key}» cambió de «{reference}» a «{current}». Comprueba la clave."
                )
            } else {
                format!(
                    "The check value for “{key}” changed from “{reference}” to “{current}”. Check the key."
                )
            }
        }
        Blocker::AmbiguousValue(code) => {
            if es {
                format!("El código «{code}» se repite. No se puede determinar su origen.")
            } else {
                format!("Code “{code}” occurs more than once. Its origin is ambiguous.")
            }
        }
        Blocker::DifferentValues(changes) => {
            let added = changes
                .iter()
                .find(|v| v.current > v.reference)
                .map(|v| v.value.as_str())
                .unwrap_or("");
            let missing = changes
                .iter()
                .find(|v| v.current < v.reference)
                .map(|v| v.value.as_str())
                .unwrap_or("");
            if es {
                format!(
                    "Cambió el contenido de la columna. Aparece «{added}» más veces y falta «{missing}». Revisa la referencia."
                )
            } else {
                format!(
                    "Column contents changed. There are more copies of “{added}” and fewer of “{missing}”. Check the reference."
                )
            }
        }
        Blocker::BlankCell {
            input,
            index,
            column,
        } => {
            if es {
                format!(
                    "Falta un valor en «{column}», registro {} del {}.",
                    index + 1,
                    file(input)
                )
            } else {
                format!(
                    "Missing value in “{column}”, record {} of the {}.",
                    index + 1,
                    file(input)
                )
            }
        }
        Blocker::IncompatibleType { column, .. } => {
            if es {
                format!(
                    "Revisa los tipos de «{column}». Usa códigos de texto y el mismo tipo en ambos archivos."
                )
            } else {
                format!(
                    "Check the types in “{column}”. Use text codes and consistent types across files."
                )
            }
        }
        Blocker::EmptyTable(_) => lang
            .t(
                "Una de las tablas no tiene registros.",
                "One table has no records.",
            )
            .into(),
        _ => lang
            .t(
                "Comprueba que los encabezados sean únicos y coincidan en ambos archivos.",
                "Check for unique, matching column headers in both files.",
            )
            .into(),
    }
}
