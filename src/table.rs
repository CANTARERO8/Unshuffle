use std::collections::HashMap;
use std::io::Read;

use crate::{Blocker, Columns, Input};

/// A flat text table. The header is separate from the data rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// Parse UTF-8 CSV without inferring types or trimming identifiers.
    pub fn read_csv(input: impl Read, delimiter: u8) -> Result<Self, csv::Error> {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .from_reader(input);
        let headers = reader.headers()?.iter().map(String::from).collect();
        let rows = reader
            .records()
            .map(|record| Ok(record?.iter().map(String::from).collect()))
            .collect::<Result<_, csv::Error>>()?;
        Ok(Self { headers, rows })
    }
}

pub(crate) struct Record<'a> {
    pub key: &'a str,
    pub anchor: &'a str,
    pub value: &'a str,
}

pub(crate) struct Index<'a> {
    pub rows: Vec<Record<'a>>,
    pub by_key: HashMap<&'a str, usize>,
    pub target: usize,
}

impl<'a> Index<'a> {
    pub fn build(table: &'a Table, input: Input, columns: Columns<'_>) -> Result<Self, Blocker> {
        if table.rows.is_empty() {
            return Err(Blocker::EmptyTable(input));
        }
        let position = |name: &str| {
            let mut matches = table.headers.iter().enumerate().filter(|(_, h)| *h == name);
            match (matches.next(), matches.next()) {
                (Some((index, _)), None) => Ok(index),
                _ => Err(Blocker::InvalidHeader {
                    input,
                    name: name.to_owned(),
                }),
            }
        };
        let key = position(columns.key)?;
        let anchor = position(columns.anchor)?;
        let target = position(columns.target)?;
        let mut rows = Vec::with_capacity(table.rows.len());
        let mut by_key = HashMap::with_capacity(table.rows.len());

        for (index, row) in table.rows.iter().enumerate() {
            if row.len() != table.headers.len() {
                return Err(Blocker::InvalidWidth { input, index });
            }
            for column in [key, anchor, target] {
                if row[column].trim().is_empty() {
                    return Err(Blocker::BlankCell {
                        input,
                        index,
                        column: table.headers[column].clone(),
                    });
                }
            }
            if let Some(first) = by_key.insert(row[key].as_str(), index) {
                return Err(Blocker::DuplicateKey {
                    input,
                    key: row[key].clone(),
                    first,
                    index,
                });
            }
            rows.push(Record {
                key: &row[key],
                anchor: &row[anchor],
                value: &row[target],
            });
        }
        Ok(Self {
            rows,
            by_key,
            target,
        })
    }

    pub fn keys_missing_from(&self, other: &Index<'_>) -> Vec<String> {
        self.rows
            .iter()
            .filter(|row| !other.by_key.contains_key(row.key))
            .map(|row| row.key.to_owned())
            .collect()
    }
}
