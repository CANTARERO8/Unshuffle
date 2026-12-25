use std::{fs::File, io, path::Path, sync::Arc};

use unshuffle_rows::{Blocker, Columns, SmartRule, excel::Sheet};

#[derive(Clone)]
pub struct Book {
    pub label: String,
    pub sheet: Arc<Sheet>,
}

impl Book {
    pub fn smart_example() -> Self {
        Self {
            label: "smart.csv".into(),
            sheet: Arc::new(
                Sheet::read_csv(&include_bytes!("../examples/smart.csv")[..], b',')
                    .expect("valid Smart Recovery example"),
            ),
        }
    }

    pub fn open(path: &Path, delimiter: u8) -> io::Result<Self> {
        let sheet = if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
        {
            Sheet::read_csv(File::open(path)?, delimiter)?
        } else {
            Sheet::open(path)?
        };
        Ok(Self {
            label: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            sheet: Arc::new(sheet),
        })
    }
}

#[derive(Clone)]
pub enum Method {
    Reference {
        book: Book,
        key: usize,
        anchor: usize,
    },
    Smart(SmartRule),
}

#[derive(Clone)]
pub struct Inputs {
    pub current: Book,
    pub method: Method,
    pub target: usize,
}

impl Inputs {
    pub fn rule(&self) -> Option<SmartRule> {
        match self.method {
            Method::Smart(rule) => Some(rule),
            Method::Reference { .. } => None,
        }
    }

    pub fn fields(&self) -> (Option<usize>, usize) {
        match self.method {
            Method::Reference { key, anchor, .. } => (Some(key), anchor),
            Method::Smart(rule) => (None, rule.evidence()),
        }
    }

    pub fn names(&self) -> [&str; 3] {
        let names = self.current.sheet.headers();
        let (key, anchor) = self.fields();
        [
            key.map_or("", |i| &names[i]),
            &names[anchor],
            &names[self.target],
        ]
    }

    fn review(&self) -> Result<unshuffle_rows::excel::ExcelReview<'_>, Blocker> {
        match &self.method {
            Method::Reference { book, .. } => {
                let [key, anchor, target] = self.names();
                self.current.sheet.review(
                    &book.sheet,
                    Columns {
                        key,
                        anchor,
                        target,
                    },
                )
            }
            Method::Smart(rule) => self.current.sheet.smart_review(self.target, *rule),
        }
    }

    pub fn export(&self, path: &Path, decisions: &[bool]) -> io::Result<()> {
        // Recreate the borrowed review from the same immutable snapshots, never
        // from files that may have changed while the user reviewed the routes.
        let review = self
            .review()
            .map_err(|_| io::Error::other("Invalid review"))?;
        review.export(path, decisions)
    }
}

pub struct Route {
    number: String,
    pub row: usize,
    pub destination: usize,
    pub source: usize,
}

pub struct Session {
    pub inputs: Inputs,
    pub example: bool,
    pub decisions: Vec<Option<bool>>,
    pub group: usize,
    pub selected: usize,
    pub preview: bool,
    pub changed: usize,
    pub routes: Vec<Route>,
    cycles: Vec<Vec<usize>>,
}

impl Session {
    pub fn example() -> Self {
        let book = |label: &str, data: &[u8]| Book {
            label: label.to_owned(),
            sheet: Arc::new(Sheet::read_csv(data, b',').expect("valid bundled CSV")),
        };
        let mut session = Self::analyze(Inputs {
            current: book("envíos-hoy.csv", include_bytes!("../examples/current.csv")),
            method: Method::Reference {
                book: book(
                    "envíos-ayer.csv",
                    include_bytes!("../examples/reference.csv"),
                ),
                key: 0,
                anchor: 1,
            },
            target: 2,
        })
        .expect("valid shipment example");
        session.example = true;
        session
    }

    pub fn analyze(inputs: Inputs) -> Result<Self, Blocker> {
        let cycles: Vec<Vec<_>> = inputs
            .review()?
            .cycles()
            .iter()
            .map(|group| group.iter().map(|change| change.current_index).collect())
            .collect();
        let mut session = Self {
            changed: cycles.iter().map(Vec::len).sum(),
            decisions: vec![None; cycles.len()],
            inputs,
            cycles,
            example: false,
            group: 0,
            selected: 0,
            preview: false,
            routes: vec![],
        };
        if !session.cycles.is_empty() {
            session.show_group(0);
        }
        Ok(session)
    }

    pub fn show_group(&mut self, group: usize) {
        self.group = group;
        self.preview = false;
        let cycle = &self.cycles[group];
        let row_count = self.inputs.current.sheet.rows().len();
        let mut rows = if self.cycles.len() == 1 && row_count <= 8 {
            (0..row_count).collect()
        } else {
            cycle.clone()
        };
        rows.sort_unstable();
        self.routes = rows
            .iter()
            .enumerate()
            .map(|(i, &row)| Route {
                number: if self.inputs.rule().is_some() {
                    (row + 1).to_string()
                } else {
                    String::new()
                },
                row,
                source: i,
                destination: i,
            })
            .collect();
        // Order the diagram like the current file, but connect values in the
        // order established by the engine, including the last-to-first edge.
        for (i, row) in cycle.iter().enumerate() {
            let a = rows.binary_search(row).unwrap();
            let b = rows.binary_search(&cycle[(i + 1) % cycle.len()]).unwrap();
            self.routes[a].destination = b;
            self.routes[b].source = a;
        }
        self.selected = rows.binary_search(&cycle[0]).unwrap();
    }

    pub fn record(&self, index: usize) -> [&str; 3] {
        let row = &self.inputs.current.sheet.rows()[self.routes[index].row];
        let (key, anchor) = self.inputs.fields();
        [
            key.map_or(&self.routes[index].number, |i| &row[i]),
            &row[anchor],
            &row[self.inputs.target],
        ]
    }

    pub fn expected(&self, index: usize) -> &str {
        self.record(self.routes[index].source)[2]
    }

    pub fn decide(&mut self, accept: bool) {
        self.decisions[self.group] = Some(accept);
        if let Some(next) = self
            .decisions
            .iter()
            .enumerate()
            .skip(self.group + 1)
            .chain(self.decisions.iter().enumerate())
            .find(|(_, v)| v.is_none())
            .map(|(i, _)| i)
        {
            self.show_group(next);
        } else {
            self.preview = accept;
        }
    }

    pub fn accepted_count(&self) -> usize {
        self.cycles
            .iter()
            .zip(&self.decisions)
            .filter(|(_, v)| **v == Some(true))
            .map(|(rows, _)| rows.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use calamine::{Reader, Xlsx, open_workbook};

    #[test]
    fn example_traces_both_directions_and_keeps_unchanged_rows() {
        let mut s = Session::example();
        assert_eq!(s.changed, 4);
        assert_eq!(s.routes.len(), 6);
        assert_eq!(s.routes[0].destination, 1);
        assert_eq!(s.expected(0), "G-705");
        assert_eq!(s.routes[2].source, 2);
        for i in 0..s.routes.len() {
            assert_eq!(s.expected(s.routes[i].destination), s.record(i)[2]);
        }
        s.decide(true);
        assert!(s.preview);
        assert_eq!(s.accepted_count(), 4);
        assert_eq!(s.record(0)[2], "G-701");
    }

    #[test]
    fn independent_decisions_use_the_loaded_files_even_if_they_change_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("now.csv");
        let reference = dir.path().join("before.csv");
        let output = dir.path().join("copy.xlsx");
        std::fs::write(
            &current,
            "ID;City;Code;Paid\n01;A;002;yes\n02;B;001;no\n03;C;004;no\n04;D;003;yes",
        )
        .unwrap();
        std::fs::write(
            &reference,
            "Code;ID;City\n004;04;D\n003;03;C\n002;02;B\n001;01;A",
        )
        .unwrap();
        let mut s = Session::analyze(Inputs {
            current: Book::open(&current, b';').unwrap(),
            method: Method::Reference {
                book: Book::open(&reference, b';').unwrap(),
                key: 0,
                anchor: 1,
            },
            target: 2,
        })
        .unwrap();
        s.decide(false);
        assert_eq!(s.group, 1);
        assert_eq!(s.record(0)[0], "03");
        s.decide(true);
        assert_eq!(s.accepted_count(), 2);
        std::fs::write(&current, "later version").unwrap();
        let decisions = s.decisions.into_iter().collect::<Option<Vec<_>>>().unwrap();
        s.inputs.export(&output, &decisions).unwrap();
        let mut book: Xlsx<_> = open_workbook(output).unwrap();
        let data = book.worksheet_range("Datos").unwrap();
        let log = book.worksheet_range("Registro de cambios").unwrap();
        assert_eq!(data[(1, 2)].to_string(), "002");
        assert_eq!(data[(3, 2)].to_string(), "003");
        assert_eq!(data[(4, 3)].to_string(), "yes");
        assert_eq!(log[(1, 7)].to_string(), "Omitido");
        assert_eq!(log[(3, 7)].to_string(), "Aplicado");
        assert_eq!(std::fs::read_to_string(&current).unwrap(), "later version");
    }
}
