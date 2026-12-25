use crate::design::*;
use crate::session::{Book, Inputs, Method};
use eframe::egui::{self, *};
use unshuffle_rows::{Blocker, Input, SmartIssue, SmartRule};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mode {
    #[default]
    Reference,
    Price,
    Code,
    Email,
}

impl Mode {
    fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Price => lang.t("Cantidad × precio = total", "Quantity × price = total"),
            Self::Code => lang.t("Código dentro de un texto", "Code inside text"),
            Self::Email => lang.t("Nombre y correo", "Name and email"),
            Self::Reference => lang.t("Con referencia", "With reference"),
        }
    }

    fn roles(self, lang: Language) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Reference => vec![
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
            ],
            Self::Price => vec![
                (
                    lang.t("Cantidad", "Quantity"),
                    lang.t(
                        "Unidades por registro, siempre mayores que cero.",
                        "Units per record, always greater than zero.",
                    ),
                ),
                (
                    lang.t("Total", "Total"),
                    lang.t(
                        "Importe original sin descuentos ni impuestos.",
                        "Original line total before discounts or taxes.",
                    ),
                ),
                (
                    lang.t("Precio a recuperar", "Price to recover"),
                    lang.t(
                        "El precio unitario que cambió de fila.",
                        "The unit price that moved.",
                    ),
                ),
            ],
            Self::Code => vec![
                (
                    lang.t("Texto de apoyo", "Supporting text"),
                    lang.t(
                        "Una nota o enlace que contiene el código completo.",
                        "A note or link containing the complete code.",
                    ),
                ),
                (
                    lang.t("Código a recuperar", "Code to recover"),
                    lang.t(
                        "Por ejemplo, una guía de envío.",
                        "For example, a tracking code.",
                    ),
                ),
            ],
            Self::Email => vec![
                (
                    lang.t("Nombre", "Name"),
                    lang.t(
                        "Usa el nombre completo de la persona.",
                        "Use the person's full name.",
                    ),
                ),
                (
                    lang.t("Correo a recuperar", "Email to recover"),
                    lang.t(
                        "La parte anterior a @ debe corresponder al nombre.",
                        "The part before @ must match the name.",
                    ),
                ),
            ],
        }
    }
}

#[derive(Default)]
pub struct Setup {
    pub files: [Option<Book>; 2],
    columns: [Option<usize>; 3],
    delimiter: usize,
    mode: Mode,
}

pub enum ActionRequest {
    Browse(usize),
    Compare(Inputs),
}

impl Setup {
    pub fn smart() -> Self {
        Self {
            mode: Mode::Price,
            ..Self::default()
        }
    }

    pub fn is_smart(&self) -> bool {
        self.mode != Mode::Reference
    }

    pub fn from_inputs(inputs: &Inputs) -> Self {
        let (key, anchor) = inputs.fields();
        let (mode, reference, first) = match &inputs.method {
            Method::Reference { book, .. } => (Mode::Reference, Some(book.clone()), key),
            Method::Smart(SmartRule::UnitPrice { quantity, .. }) => {
                (Mode::Price, None, Some(*quantity))
            }
            Method::Smart(SmartRule::EmbeddedCode { .. }) => (Mode::Code, None, None),
            Method::Smart(SmartRule::NameEmail { .. }) => (Mode::Email, None, None),
        };
        Self {
            files: [Some(inputs.current.clone()), reference],
            columns: [first, Some(anchor), Some(inputs.target)],
            mode,
            ..Self::default()
        }
    }

    fn inputs(&self) -> Option<Inputs> {
        let [first, evidence, target] = self.columns;
        let anchor = evidence?;
        let method = match self.mode {
            Mode::Reference => Method::Reference {
                book: self.files[1].clone()?,
                key: first?,
                anchor,
            },
            Mode::Price => Method::Smart(SmartRule::UnitPrice {
                quantity: first?,
                total: anchor,
            }),
            Mode::Code => Method::Smart(SmartRule::EmbeddedCode { text: anchor }),
            Mode::Email => Method::Smart(SmartRule::NameEmail { name: anchor }),
        };
        Some(Inputs {
            current: self.files[0].clone()?,
            method,
            target: target?,
        })
    }

    pub fn separator(&self) -> u8 {
        [b',', b';', b'\t'][self.delimiter]
    }

    pub fn set_file(&mut self, index: usize, book: Book) {
        if index == 1 {
            self.mode = Mode::Reference;
        }
        self.files[index] = Some(book);
        self.columns = [None; 3];
    }

    fn load_sample(&mut self) {
        self.set_file(0, Book::smart_example());
        self.columns = match self.mode {
            Mode::Price => [Some(0), Some(1), Some(2)],
            Mode::Code => [None, Some(3), Some(4)],
            Mode::Email => [None, Some(5), Some(6)],
            Mode::Reference => unreachable!(),
        };
    }

    pub fn show(&mut self, ui: &mut Ui, lang: Language) -> Option<ActionRequest> {
        ui.add_space(16.);
        let bar = strip(ui, 68.);
        let switch = if self.is_smart() {
            Mode::Reference.label(lang)
        } else {
            "Smart Recovery"
        };
        if button(ui, right(bar, 165.), switch, Action::Link) {
            self.mode = if self.is_smart() {
                Mode::Reference
            } else {
                Mode::Price
            };
            self.columns = [None; 3];
        }
        let smart = self.is_smart();
        let mut heading = ui.new_child(UiBuilder::new().max_rect(left(bar, bar.width() - 180.)));
        if smart {
            title(&mut heading, "Smart ", "Recovery");
            body(ui, lang.t(
                "Trabaja con un solo archivo. Elige una regla basada en columnas que siguen intactas.",
                "Use one file. Choose a rule based on columns that are still intact."
            ), MUTED);
        } else {
            title(
                &mut heading,
                lang.t("Elige ", "Choose "),
                lang.t("dos archivos", "two files"),
            );
            body(ui, lang.t(
                "Compara la tabla actual con una copia anterior de confianza. Los originales quedan intactos.",
                "Compare your current table with a trusted earlier copy. Both originals stay intact."
            ), MUTED);
        }
        ui.add_space(18.);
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
        for i in 0..if smart { 1 } else { 2 } {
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
        if smart {
            let row = strip(ui, 66.);
            line(ui, row.left_top(), row.right_top(), RULE, 1.);
            label(
                ui,
                left(row, 175.),
                lang.t("Relación", "Relationship"),
                book(21.),
                INK,
                Align2::LEFT_CENTER,
            );
            let mut select = ui.new_child(
                UiBuilder::new()
                    .max_rect(row.with_min_x(row.left() + 181.))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let choice = egui::ComboBox::from_id_salt("relationship")
                .width(275.)
                .selected_text(self.mode.label(lang))
                .show_ui(&mut select, |ui| {
                    for mode in [Mode::Price, Mode::Code, Mode::Email] {
                        let response = ui.selectable_value(&mut self.mode, mode, mode.label(lang));
                        if response.changed() {
                            self.columns = [None; 3];
                        }
                        if response.clicked() {
                            ui.close();
                            return true;
                        }
                    }
                    false
                });
            if choice.inner == Some(true) {
                choice.response.request_focus();
            }
            if self.files[0].is_none()
                && button(
                    ui,
                    right(row, 156.),
                    lang.t("Probar ejemplo", "Try example"),
                    Action::Link,
                )
            {
                self.load_sample();
            }
        }
        let end = strip(ui, 1.);
        line(ui, end.left_top(), end.right_top(), INK, 1.);
        ui.add_space(12.);
        if self.files[0].is_none() || (!smart && self.files[1].is_none()) {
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
        }
        let current = self.files[0].as_ref()?;
        let bar = strip(ui, 46.);
        label(
            ui,
            left(bar, 370.),
            lang.t("Identifica las columnas", "Match the columns"),
            book(24.),
            INK,
            Align2::LEFT_CENTER,
        );
        if !smart
            && button(
                ui,
                right(bar, 176.),
                lang.t("Intercambiar archivos", "Swap files"),
                Action::Link,
            )
        {
            self.files.swap(0, 1);
            self.columns = [None; 3];
            return None;
        }
        let options: Vec<_> = current
            .sheet
            .headers()
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                smart
                    || self.files[1]
                        .as_ref()
                        .is_some_and(|f| f.sheet.headers().contains(h))
            })
            .collect();
        let roles = self.mode.roles(lang);
        let offset = 3 - roles.len();
        if options.len() < roles.len() {
            body(
                ui,
                if smart {
                    lang.t(
                        "Faltan columnas para esta regla. Revisa el separador del CSV.",
                        "This rule needs more columns. Check the CSV delimiter.",
                    )
                } else {
                    lang.t("Las tablas necesitan tres encabezados en común. Comprueba los nombres y el separador CSV.",
                    "The files need three common headers. Check the names and CSV delimiter.")
                },
                RUST,
            );
            return None;
        }
        if self.mode == Mode::Email {
            body(
                ui,
                lang.t(
                    "Las coincidencias son probables. Verifica la identidad antes de aprobar.",
                    "Matches are probable. Confirm each identity before approving.",
                ),
                RUST,
            );
        }
        ui.add_space(8.);
        for (role, (title, hint)) in roles.into_iter().enumerate() {
            let i = role + offset;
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
        if let Some(inputs) = self.inputs() {
            if button(
                ui,
                right(row, 195.),
                if smart {
                    lang.t("Analizar archivo", "Analyze file")
                } else {
                    lang.t("Comparar archivos", "Compare files")
                },
                Action::Main,
            ) {
                return Some(ActionRequest::Compare(inputs));
            }
        } else {
            label(
                ui,
                row,
                lang.t(
                    "Elige una columna distinta para cada campo.",
                    "Choose a different column for each field.",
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
        Blocker::Indeterminate { index, reason } => {
            let message = match reason {
                SmartIssue::InvalidAmount => lang.t(
                    "Usa una sola moneda, cantidades positivas e importes válidos.",
                    "Use one currency, positive quantities and valid amounts.",
                ),
                SmartIssue::InvalidEmail => lang.t(
                    "El correo no sigue el patrón de nombre completo.",
                    "The email does not follow the full-name pattern.",
                ),
                SmartIssue::NoMatch => lang.t(
                    "Ningún valor de la columna coincide con la regla.",
                    "No value in the column matches the rule.",
                ),
                SmartIssue::Ambiguous => lang.t(
                    "Hay más de una coincidencia posible.",
                    "There is more than one possible match.",
                ),
                SmartIssue::ConflictingRows => lang.t(
                    "Varias filas requieren el mismo valor o su origen es ambiguo.",
                    "Several rows need the same value or the source is ambiguous.",
                ),
            };
            if es {
                format!(
                    "Resultado indeterminado en el registro {}. {message}",
                    index + 1
                )
            } else {
                format!("Unresolved match at record {}. {message}", index + 1)
            }
        }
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
                    "Revisa los tipos de «{column}». Usa un tipo uniforme por columna y guarda los códigos como texto."
                )
            } else {
                format!(
                    "Check the types in “{column}”. Use one consistent type per column and store codes as text."
                )
            }
        }
        Blocker::EmptyTable(_) => lang
            .t(
                "Una de las tablas no tiene registros.",
                "One table has no records.",
            )
            .into(),
        Blocker::InvalidHeader { name, .. } => {
            if es {
                format!("Comprueba que el encabezado «{name}» exista y sea único.")
            } else {
                format!("Check that the header “{name}” exists and is unique.")
            }
        }
        _ => lang
            .t(
                "Elige columnas distintas con encabezados válidos.",
                "Choose distinct columns with valid headers.",
            )
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;

    #[test]
    fn each_example_survives_reopening_the_form_and_requires_decisions() {
        for (mode, expected) in [
            (Mode::Price, "800"),
            (Mode::Code, "G-705"),
            (Mode::Email, "maria.lopez@example.org"),
        ] {
            let mut form = Setup {
                mode,
                ..Setup::smart()
            };
            form.load_sample();
            let inputs = form.inputs().unwrap();
            let reopened = Setup::from_inputs(&inputs);
            assert!(reopened.files[1].is_none());
            let mut session = Session::analyze(reopened.inputs().unwrap()).unwrap();
            assert_eq!(session.changed, 4);
            assert_eq!(session.record(0)[0], "1");
            assert_eq!(session.expected(0), expected);
            assert_eq!(session.decisions, [None, None]);
            session.decide(true);
            assert_eq!(session.record(0)[0], "4");
            session.decide(false);
            assert_eq!(session.accepted_count(), 2);
        }
    }
}
