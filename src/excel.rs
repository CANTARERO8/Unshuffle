//! Value-only XLSX import, review and verified export.

use std::fs::File;
use std::io::{self, BufReader};
use std::path::Path;

use calamine::{Cell, Data, ExcelDateTime, ExcelDateTimeType, Range, Reader, Xlsx};
use rust_xlsxwriter::utility::{quote_sheet_name, row_col_to_cell};
use tempfile::NamedTempFile;

use crate::{Blocker, Change, Columns, Input, Review, SmartRule, Table, analyze, analyze_smart};

mod write;

const DATA: &str = "Datos";
const LOG: &str = "Registro de cambios";
type Book = Xlsx<BufReader<File>>;

/// One flat sheet. The engine compares text, while export uses the typed cells.
#[derive(Debug)]
pub struct Sheet {
    name: String,
    values: Range<Data>,
    table: Table,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn require_xlsx(path: &Path) -> io::Result<()> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Se requiere un archivo .xlsx.",
        ));
    }
    Ok(())
}

fn read_values(book: &mut Book, name: &str) -> io::Result<Range<Data>> {
    let epoch_1904 = book.has_1904_epoch();
    let mut reader = book
        .worksheet_cells_reader(name)
        .map_err(io::Error::other)?;
    let mut cells = Vec::new();
    while let Some(cell) = reader
        .next_cell_with_formula_metadata()
        .map_err(io::Error::other)?
    {
        let (row, col) = cell.pos;
        let address = || row_col_to_cell(row, col as u16);
        if cell.formula.is_some() {
            return Err(invalid(format!(
                "Hay una fórmula en {}. Usa una copia con valores.",
                address()
            )));
        }
        let value = match Data::from(cell.value) {
            Data::Empty => continue,
            Data::String(s) if s.is_empty() => continue,
            Data::Int(n) => Data::Float(n as f64),
            Data::Float(n) if !n.is_finite() => {
                return Err(invalid(format!("Número no válido en {}.", address())));
            }
            Data::DateTime(date) if epoch_1904 => {
                // The exported workbook uses the 1900 calendar. Durations have no epoch.
                let (serial, kind) = if date.is_duration() {
                    (date.as_f64(), ExcelDateTimeType::TimeDelta)
                } else {
                    (date.as_f64() + 1462.0, ExcelDateTimeType::DateTime)
                };
                Data::DateTime(ExcelDateTime::new(serial, kind, false))
            }
            Data::Error(_) | Data::DateTimeIso(_) | Data::DurationIso(_) => {
                return Err(invalid(format!(
                    "Valor de Excel no admitido en {}.",
                    address()
                )));
            }
            other => other,
        };
        cells.push(Cell::new(cell.pos, value));
    }
    Range::from_sparse(cells).map_err(io::Error::other)
}

impl Sheet {
    /// Keep CSV cells literal when using the same review and export path as XLSX.
    pub fn read_csv(input: impl io::Read, delimiter: u8) -> io::Result<Self> {
        let table = Table::read_csv(input, delimiter)?;
        let width = table.headers.len();
        if !(1..=16_384).contains(&width) || table.rows.len() >= 1_048_576 {
            return Err(invalid(
                "La tabla está vacía o supera los límites de Excel.",
            ));
        }
        let mut values = Range::new((0, 0), (table.rows.len() as u32, width as u32 - 1));
        for (r, row) in std::iter::once(&table.headers)
            .chain(&table.rows)
            .enumerate()
        {
            for (c, text) in row.iter().enumerate() {
                if !text.is_empty() {
                    values[(r, c)] = Data::String(text.clone());
                }
            }
        }
        Ok(Self {
            name: "CSV".to_owned(),
            values,
            table,
        })
    }

    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        require_xlsx(path)?;
        let mut book = Book::new(BufReader::new(File::open(path)?)).map_err(io::Error::other)?;
        let names = book.sheet_names();
        let [name] = names.as_slice() else {
            return Err(invalid("Se admite una sola hoja de datos por archivo."));
        };
        let name = name.to_owned();
        if book.vba_project().map_err(io::Error::other)?.is_some() {
            return Err(invalid("El archivo contiene macros."));
        }
        if !book
            .merge_cells_by_sheet_name(&name)
            .map_err(io::Error::other)?
            .is_empty()
        {
            return Err(invalid("La hoja contiene celdas combinadas."));
        }
        let values = read_values(&mut book, &name)?;
        let mut rows = values.rows();
        let first = rows.next().ok_or_else(|| invalid("La hoja está vacía."))?;
        let mut headers = Vec::with_capacity(first.len());
        for cell in first {
            match cell {
                Data::String(name) if !name.trim().is_empty() => headers.push(name.clone()),
                _ => return Err(invalid("Cada columna necesita un encabezado de texto.")),
            }
        }
        let rows = rows
            .map(|row| row.iter().map(ToString::to_string).collect())
            .collect();
        Ok(Self {
            name,
            values,
            table: Table { headers, rows },
        })
    }

    pub fn headers(&self) -> &[String] {
        &self.table.headers
    }

    pub fn rows(&self) -> &[Vec<String>] {
        &self.table.rows
    }

    fn address(&self, index: usize, column: usize) -> String {
        let (row, col) = self.values.start().expect("sheet has a header");
        let cell = row_col_to_cell(row + 1 + index as u32, col as u16 + column as u16);
        format!("{}!{cell}", quote_sheet_name(&self.name))
    }

    /// The target must be text. Key and anchor types must agree within and
    /// across the inputs so that a numeric 12 cannot impersonate the text "12".
    pub fn review<'a>(
        &'a self,
        reference: &'a Self,
        columns: Columns<'_>,
    ) -> Result<ExcelReview<'a>, Blocker> {
        let review = analyze(&self.table, &reference.table, columns)?;
        let mut reference_target = 0;
        for name in [columns.key, columns.anchor, columns.target] {
            let mut kind = None;
            for (sheet, input) in [(self, Input::Current), (reference, Input::Reference)] {
                let col = sheet
                    .headers()
                    .iter()
                    .position(|h| h == name)
                    .expect("validated header");
                if name == columns.target && input == Input::Reference {
                    reference_target = col;
                }
                for (index, row) in sheet.values.rows().skip(1).enumerate() {
                    let value = &row[col];
                    let ty = std::mem::discriminant(value);
                    if *kind.get_or_insert(ty) != ty
                        || (name == columns.target && !matches!(value, Data::String(_)))
                    {
                        return Err(Blocker::IncompatibleType {
                            input,
                            index,
                            column: name.to_owned(),
                        });
                    }
                }
            }
        }
        Ok(ExcelReview {
            current: self,
            source: reference,
            review,
            source_target: reference_target,
            key: columns.key.to_owned(),
            smart: None,
        })
    }

    /// Match a column against evidence in this sheet, keeping the original
    /// typed cell for every proposal, including numeric Excel prices.
    pub fn smart_review(&self, target: usize, rule: SmartRule) -> Result<ExcelReview<'_>, Blocker> {
        let review = analyze_smart(&self.table, target, rule)?;
        for column in rule.columns(target) {
            let mut kind = None;
            for (index, row) in self.values.rows().skip(1).enumerate() {
                let ty = std::mem::discriminant(&row[column]);
                let valid = matches!(row[column], Data::String(_))
                    || (matches!(rule, SmartRule::UnitPrice { .. })
                        && matches!(row[column], Data::Float(_)));
                if !valid || *kind.get_or_insert(ty) != ty {
                    return Err(Blocker::IncompatibleType {
                        input: Input::Current,
                        index,
                        column: self.headers()[column].clone(),
                    });
                }
            }
        }
        Ok(ExcelReview {
            current: self,
            source: self,
            review,
            source_target: target,
            key: self.headers()[rule.evidence()].clone(),
            smart: Some(rule),
        })
    }
}

#[derive(Debug)]
pub struct ExcelReview<'a> {
    current: &'a Sheet,
    source: &'a Sheet,
    review: Review<'a>,
    source_target: usize,
    key: String,
    smart: Option<SmartRule>,
}

impl<'a> ExcelReview<'a> {
    pub fn cycles(&self) -> &[Vec<Change<'a>>] {
        self.review.cycles()
    }

    /// Record one explicit decision per complete cycle, including declined ones.
    /// Reopen both sheets and compare every value before publishing the new file.
    pub fn export(&self, path: impl AsRef<Path>, decisions: &[bool]) -> io::Result<()> {
        let path = path.as_ref();
        require_xlsx(path)?;
        if decisions.len() != self.cycles().len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Falta una decisión por intercambio.",
            ));
        }
        let mut data = self.current.values.clone();
        let target = self.review.target;
        let mut approvals = decisions.iter().copied();
        self.review.apply(
            |_| approvals.next().expect("one decision per cycle"),
            |change| {
                data[(change.current_index + 1, target)] =
                    self.source.values[(change.reference_index + 1, self.source_target)].clone()
            },
        );
        let log = self.change_log(decisions);
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = NamedTempFile::new_in(directory)?;
        write::save(temp.as_file_mut(), &data, &log).map_err(io::Error::other)?;
        temp.as_file().sync_all()?;

        let mut book = Book::new(BufReader::new(temp.reopen()?)).map_err(io::Error::other)?;
        if book.sheet_names() != [DATA, LOG]
            || read_values(&mut book, DATA)?.rows().ne(data.rows())
            || read_values(&mut book, LOG)?.rows().ne(log.rows())
        {
            return Err(invalid(
                "La copia no coincide con los datos y decisiones de la revisión.",
            ));
        }
        drop(book);
        // Another process may create the destination while we verify the file.
        temp.persist_noclobber(path).map_err(|e| e.error)?;
        Ok(())
    }

    fn change_log(&self, decisions: &[bool]) -> Range<Data> {
        let mut headers = vec![
            "Intercambio",
            &self.key,
            "Columna",
            "Celda actual",
            "Valor anterior",
            "Propuesta",
            if self.smart.is_some() {
                "Celda de origen"
            } else {
                "Celda de referencia"
            },
            "Decisión",
        ];
        if self.smart.is_some() {
            headers.extend(["Regla", "Evidencia", "Certeza"]);
        }
        let size = self.cycles().iter().map(Vec::len).sum::<usize>();
        let mut log = Range::new((0, 0), (size as u32, headers.len() as u32 - 1));
        for (col, name) in headers.into_iter().enumerate() {
            log[(0, col)] = Data::String(name.to_owned());
        }
        let mut index = 1;
        for (group, cycle) in self.cycles().iter().enumerate() {
            for change in cycle {
                let action = if decisions[group] {
                    "Aplicado"
                } else {
                    "Omitido"
                };
                let row = [
                    Data::Float((group + 1) as f64),
                    Data::String(change.key.to_owned()),
                    Data::String(self.current.headers()[self.review.target].clone()),
                    Data::String(
                        self.current
                            .address(change.current_index, self.review.target),
                    ),
                    Data::String(change.before.to_owned()),
                    Data::String(change.after.to_owned()),
                    Data::String(
                        self.source
                            .address(change.reference_index, self.source_target),
                    ),
                    Data::String(action.to_owned()),
                ];
                for (col, value) in row.into_iter().enumerate() {
                    log[(index, col)] = value;
                }
                if let Some(rule) = self.smart {
                    let cell = |column| self.current.address(change.current_index, column);
                    let (description, evidence) = match rule {
                        SmartRule::UnitPrice { quantity, total } => (
                            "Cantidad × precio = total",
                            format!(
                                "{} × {} = {}",
                                cell(quantity),
                                self.source
                                    .address(change.reference_index, self.source_target),
                                cell(total)
                            ),
                        ),
                        SmartRule::EmbeddedCode { text } => ("Código en texto", cell(text)),
                        SmartRule::NameEmail { name } => ("Nombre y correo", cell(name)),
                    };
                    log[(index, 8)] = Data::String(description.into());
                    log[(index, 9)] = Data::String(evidence);
                    log[(index, 10)] = Data::String(
                        if rule.is_probable() {
                            "Probable"
                        } else {
                            "Verificada por regla"
                        }
                        .into(),
                    );
                }
                index += 1;
            }
        }
        log
    }
}
