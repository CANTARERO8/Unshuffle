//! Recover a misplaced column by reviewing complete permutations.

pub mod excel;
mod smart;
pub use smart::{SmartIssue, SmartRule, analyze_smart};
mod table;
pub use table::Table;

use std::collections::HashMap;
use table::Index;

#[derive(Clone, Copy, Debug)]
pub struct Columns<'a> {
    pub key: &'a str,
    /// An independent field that must still agree for every key.
    pub anchor: &'a str,
    pub target: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Input {
    Current,
    Reference,
}

#[derive(Debug, Eq, PartialEq)]
pub struct CountDifference {
    pub value: String,
    pub current: usize,
    pub reference: usize,
}

/// No recovery is offered for a blocked comparison. Indices exclude the header
/// and start at zero, even for CSV records containing embedded newlines.
#[derive(Debug, Eq, PartialEq)]
pub enum Blocker {
    InvalidColumns,
    EmptyTable(Input),
    InvalidHeader {
        input: Input,
        name: String,
    },
    InvalidWidth {
        input: Input,
        index: usize,
    },
    BlankCell {
        input: Input,
        index: usize,
        column: String,
    },
    IncompatibleType {
        input: Input,
        index: usize,
        column: String,
    },
    DuplicateKey {
        input: Input,
        key: String,
        first: usize,
        index: usize,
    },
    DifferentKeys {
        only_current: Vec<String>,
        only_reference: Vec<String>,
    },
    AnchorMismatch {
        key: String,
        current: String,
        reference: String,
    },
    DifferentValues(Vec<CountDifference>),
    AmbiguousValue(String),
    Indeterminate {
        index: usize,
        reason: SmartIssue,
    },
}

/// The proposed replacement for one cell, with zero-based data row indices.
#[derive(Debug, Eq, PartialEq)]
pub struct Change<'a> {
    pub key: &'a str,
    pub current_index: usize,
    /// Source of the proposed value. In Smart Recovery this is an input row.
    pub reference_index: usize,
    pub before: &'a str,
    pub after: &'a str,
}

/// Borrow the input data so a decision cannot be applied to a different table.
#[derive(Debug)]
pub struct Review<'a> {
    current: &'a Table,
    target: usize,
    cycles: Vec<Vec<Change<'a>>>,
}

impl<'a> Review<'a> {
    /// Each value moves to the next key in its cycle, wrapping at the end.
    pub fn cycles(&self) -> &[Vec<Change<'a>>] {
        &self.cycles
    }

    /// Copy the current table and replace only the cells in approved cycles.
    pub fn recover(&self, approve: impl FnMut(&[Change<'a>]) -> bool) -> Table {
        let mut result = self.current.clone();
        self.apply(approve, |change| {
            change
                .after
                .clone_into(&mut result.rows[change.current_index][self.target]);
        });
        result
    }

    fn apply(
        &self,
        mut approve: impl FnMut(&[Change<'a>]) -> bool,
        mut write: impl FnMut(&Change<'a>),
    ) {
        for cycle in &self.cycles {
            if approve(cycle) {
                cycle.iter().for_each(&mut write);
            }
        }
    }
}

#[derive(Default)]
struct Occurrences {
    current: usize,
    reference: usize,
    // Position in the current table of the key that owned this value.
    owner: usize,
}

/// Compare by key, never by physical position. A successful review with no
/// cycles means the target already agrees with the reference for every key.
pub fn analyze<'a>(
    current: &'a Table,
    reference: &'a Table,
    columns: Columns<'_>,
) -> Result<Review<'a>, Blocker> {
    let Columns {
        key,
        anchor,
        target,
    } = columns;
    if [key, anchor, target]
        .iter()
        .any(|name| name.trim().is_empty())
        || key == anchor
        || key == target
        || anchor == target
    {
        return Err(Blocker::InvalidColumns);
    }

    let now = Index::build(current, Input::Current, columns)?;
    let old = Index::build(reference, Input::Reference, columns)?;
    let only_current = now.keys_missing_from(&old);
    let only_reference = old.keys_missing_from(&now);
    if !only_current.is_empty() || !only_reference.is_empty() {
        return Err(Blocker::DifferentKeys {
            only_current,
            only_reference,
        });
    }

    let mut counts: HashMap<&str, Occurrences> = HashMap::with_capacity(now.rows.len());
    for (index, row) in now.rows.iter().enumerate() {
        let original = &old.rows[old.by_key[row.key]];
        if row.anchor != original.anchor {
            return Err(Blocker::AnchorMismatch {
                key: row.key.to_owned(),
                current: row.anchor.to_owned(),
                reference: original.anchor.to_owned(),
            });
        }
        counts.entry(row.value).or_default().current += 1;
        let expected = counts.entry(original.value).or_default();
        expected.reference += 1;
        expected.owner = index;
    }

    let mut differences: Vec<_> = counts
        .iter()
        .filter(|(_, count)| count.current != count.reference)
        .map(|(&value, count)| CountDifference {
            value: value.to_owned(),
            current: count.current,
            reference: count.reference,
        })
        .collect();
    if !differences.is_empty() {
        differences.sort_unstable_by(|a, b| a.value.cmp(&b.value));
        return Err(Blocker::DifferentValues(differences));
    }

    let cycles = trace_cycles(now.rows.len(), |index| {
        let row = &now.rows[index];
        let reference_index = old.by_key[row.key];
        let after = old.rows[reference_index].value;
        if row.value == after {
            return Ok(None);
        }
        let count = &counts[row.value];
        if count.current > 1 {
            return Err(Blocker::AmbiguousValue(row.value.to_owned()));
        }
        Ok(Some((
            count.owner,
            Change {
                key: row.key,
                current_index: index,
                reference_index,
                before: row.value,
                after,
            },
        )))
    })?;
    Ok(Review {
        current,
        target: now.target,
        cycles,
    })
}

// Both strategies establish a permutation before exposing any exchange.
fn trace_cycles<'a>(
    len: usize,
    step: impl Fn(usize) -> Result<Option<(usize, Change<'a>)>, Blocker>,
) -> Result<Vec<Vec<Change<'a>>>, Blocker> {
    let mut visited = vec![false; len];
    let mut cycles = Vec::new();
    for start in 0..len {
        let mut cycle = Vec::new();
        let mut index = start;
        while !visited[index] {
            visited[index] = true;
            let Some((next, change)) = step(index)? else {
                break;
            };
            cycle.push(change);
            index = next;
        }
        if !cycle.is_empty() {
            debug_assert_eq!(index, start);
            cycles.push(cycle);
        }
    }
    Ok(cycles)
}
