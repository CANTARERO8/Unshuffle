//! Single-table recovery. The user supplies the relationship, not the answers.
use std::collections::HashMap;

use crate::{Blocker, Change, Input, Review, Table, trace_cycles};

/// Zero-based columns of independent evidence in the current table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartRule {
    UnitPrice { quantity: usize, total: usize },
    EmbeddedCode { text: usize },
    NameEmail { name: usize },
}

impl SmartRule {
    pub(crate) fn columns(self, target: usize) -> Vec<usize> {
        let mut fields = vec![target, self.evidence()];
        if let Self::UnitPrice { quantity, .. } = self {
            fields.push(quantity);
        }
        fields
    }

    pub fn evidence(self) -> usize {
        match self {
            Self::UnitPrice { total, .. } => total,
            Self::EmbeddedCode { text } => text,
            Self::NameEmail { name } => name,
        }
    }

    pub fn is_probable(self) -> bool {
        matches!(self, Self::NameEmail { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartIssue {
    InvalidAmount,
    InvalidEmail,
    NoMatch,
    Ambiguous,
    ConflictingRows,
}

fn uncertain(index: usize, reason: SmartIssue) -> Blocker {
    Blocker::Indeterminate { index, reason }
}

/// Propose only closed exchanges of existing values. A rule that fails to
/// account for the entire column blocks recovery, including partial exchanges.
pub fn analyze_smart(
    current: &Table,
    target: usize,
    rule: SmartRule,
) -> Result<Review<'_>, Blocker> {
    let fields = rule.columns(target);
    for (i, &field) in fields.iter().enumerate() {
        let name = current.headers.get(field).ok_or(Blocker::InvalidColumns)?;
        if fields[..i].contains(&field) || name.trim().is_empty() {
            return Err(Blocker::InvalidColumns);
        }
        if current.headers.iter().filter(|n| *n == name).count() != 1 {
            return Err(Blocker::InvalidHeader {
                input: Input::Current,
                name: name.clone(),
            });
        }
    }
    if current.rows.is_empty() {
        return Err(Blocker::EmptyTable(Input::Current));
    }
    for (index, row) in current.rows.iter().enumerate() {
        if row.len() != current.headers.len() {
            return Err(Blocker::InvalidWidth {
                input: Input::Current,
                index,
            });
        }
        for &field in &fields {
            if row[field].trim().is_empty() {
                return Err(Blocker::BlankCell {
                    input: Input::Current,
                    index,
                    column: current.headers[field].clone(),
                });
            }
        }
    }

    let rows = &current.rows;
    let expected = match rule {
        SmartRule::UnitPrice { quantity, total } => match_prices(rows, target, quantity, total)?,
        SmartRule::EmbeddedCode { text } => match_codes(rows, target, text)?,
        SmartRule::NameEmail { name } => match_emails(rows, target, name)?,
    };

    // Resolve fixed points first. Two indistinguishable displaced copies
    // cannot justify picking a particular source cell for the audit log.
    let mut sources = HashMap::new();
    let mut owners = HashMap::new();
    for (i, &after) in expected.iter().enumerate() {
        let before = rows[i][target].as_str();
        if before == after {
            continue;
        }
        if sources.insert(before, i).is_some() || owners.insert(after, i).is_some() {
            return Err(uncertain(i, SmartIssue::ConflictingRows));
        }
    }
    for (i, &after) in expected.iter().enumerate() {
        if after != rows[i][target] && !sources.contains_key(after) {
            return Err(uncertain(i, SmartIssue::ConflictingRows));
        }
    }
    let cycles = trace_cycles(rows.len(), |i| {
        let before = rows[i][target].as_str();
        let after = expected[i];
        if before == after {
            return Ok(None);
        }
        Ok(Some((
            owners[before],
            Change {
                key: &rows[i][rule.evidence()],
                current_index: i,
                reference_index: sources[after],
                before,
                after,
            },
        )))
    })?;
    Ok(Review {
        current,
        target,
        cycles,
    })
}

fn match_prices(
    rows: &[Vec<String>],
    target: usize,
    quantity: usize,
    total: usize,
) -> Result<Vec<&str>, Blocker> {
    let mut currency = None;
    let mut money = |value: &str| {
        let (amount, prefix) = amount(value)?;
        if let Some(symbol) = prefix
            && *currency.get_or_insert(symbol) != symbol
        {
            return None;
        }
        Some(amount)
    };
    let mut prices = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        let value = row[target].as_str();
        let price = money(value).ok_or(uncertain(i, SmartIssue::InvalidAmount))?;
        if prices
            .insert(price, value)
            .is_some_and(|other| other != value)
        {
            return Err(uncertain(i, SmartIssue::Ambiguous));
        }
    }
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let invalid = || uncertain(i, SmartIssue::InvalidAmount);
            let q = amount(&row[quantity])
                .and_then(|(n, prefix)| (prefix.is_none() && n > 0).then_some(n))
                .ok_or_else(invalid)?;
            let n = money(&row[total])
                .and_then(|n| n.checked_mul(SCALE))
                .ok_or_else(invalid)?;
            if n % q != 0 {
                return Err(uncertain(i, SmartIssue::NoMatch));
            }
            prices
                .get(&(n / q))
                .copied()
                .ok_or(uncertain(i, SmartIssue::NoMatch))
        })
        .collect()
}

fn match_codes(rows: &[Vec<String>], target: usize, text: usize) -> Result<Vec<&str>, Blocker> {
    let codes: std::collections::HashSet<_> = rows.iter().map(|r| r[target].as_str()).collect();
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let mut found = row[text]
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
                .filter_map(|token| codes.get(token).copied());
            let first = found.next().ok_or(uncertain(i, SmartIssue::NoMatch))?;
            if found.any(|other| other != first) {
                return Err(uncertain(i, SmartIssue::Ambiguous));
            }
            Ok(first)
        })
        .collect()
}

fn match_emails(rows: &[Vec<String>], target: usize, name: usize) -> Result<Vec<&str>, Blocker> {
    let mut emails = HashMap::new();
    for (i, row) in rows.iter().enumerate() {
        let mail = row[target].as_str();
        let Some((local, domain)) = mail.split_once('@') else {
            return Err(uncertain(i, SmartIssue::InvalidEmail));
        };
        if domain.is_empty()
            || domain.contains('@')
            || mail.contains(char::is_whitespace)
            || !local
                .chars()
                .all(|c| c.is_alphabetic() || matches!(c, '.' | '-' | '_'))
        {
            return Err(uncertain(i, SmartIssue::InvalidEmail));
        }
        let key = name_key(local);
        if key.is_empty() || emails.insert(key, mail).is_some() {
            return Err(uncertain(i, SmartIssue::Ambiguous));
        }
    }
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let name = &row[name];
            if !name
                .chars()
                .all(|c| c.is_alphabetic() || c.is_whitespace() || matches!(c, '-' | '\'' | '.'))
            {
                return Err(uncertain(i, SmartIssue::NoMatch));
            }
            emails
                .get(&name_key(name))
                .copied()
                .ok_or(uncertain(i, SmartIssue::NoMatch))
        })
        .collect()
}

// Compare fixed-point values, never a rounded floating-point quotient.
const SCALE: i128 = 1_000_000;

fn amount(text: &str) -> Option<(i128, Option<&'static str>)> {
    let s = text.trim();
    let currency = ["C$", "$"].into_iter().find(|prefix| s.starts_with(prefix));
    let s = currency.map_or(s, |prefix| s[prefix.len()..].trim_start());
    let (units, fraction) = if let Some(parts) = s.split_once('.') {
        parts
    } else if currency.is_none()
        && let Some((a, b)) = s.split_once(',')
    {
        // "1,200" could mean 1200 or 1.2. Do not guess the locale.
        if b.len() > 2 {
            return None;
        }
        (a, b)
    } else {
        (s, "")
    };
    if units.is_empty()
        || fraction.len() > 6
        || s.ends_with(['.', ','])
        || !fraction.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let mut value = 0i128;
    let grouped = units.contains(',');
    for (i, group) in units.split(',').enumerate() {
        if group.is_empty() || (grouped && (group.len() > 3 || (i > 0 && group.len() != 3))) {
            return None;
        }
        for c in group.bytes() {
            if !c.is_ascii_digit() {
                return None;
            }
            value = value.checked_mul(10)?.checked_add(i128::from(c - b'0'))?;
        }
    }
    let tail = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i128>().ok()?
    };
    let scaled = value
        .checked_mul(SCALE)?
        .checked_add(tail * 10i128.pow(6 - fraction.len() as u32))?;
    Some((scaled, currency))
}

fn name_key(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}
