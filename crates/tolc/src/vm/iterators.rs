//! Iterator values.

use std::fmt;

use super::{list::List, range::Range, value::Value};

/// The concrete iterator implementations.
#[derive(Debug, PartialEq)]
pub enum IteratorKind {
    Range { range: Range, current: i64 },
    List { items: Vec<Value>, index: usize },
}

/// A value produced by `iter()` or consumed by `bawat`.
#[derive(Debug, PartialEq)]
pub struct TolIterator {
    pub kind: IteratorKind,
}

impl TolIterator {
    pub fn from_range(range: Range) -> Self {
        let current = range.start;
        Self {
            kind: IteratorKind::Range { range, current },
        }
    }

    pub fn from_list(list: &List) -> Self {
        Self {
            kind: IteratorKind::List {
                items: list.items.clone(),
                index: 0,
            },
        }
    }

    pub fn from_items(items: Vec<Value>) -> Self {
        Self {
            kind: IteratorKind::List { items, index: 0 },
        }
    }
}

impl std::iter::Iterator for TolIterator {
    type Item = Value;

    fn next(&mut self) -> Option<Value> {
        match &mut self.kind {
            IteratorKind::Range { range, current } => {
                if range.is_done(*current) {
                    return None;
                }
                let value = *current;
                *current += range.step;
                Some(Value::Int(value))
            }
            IteratorKind::List { items, index } => {
                let item = items.get(*index).cloned();
                if item.is_some() {
                    *index += 1;
                }
                item
            }
        }
    }
}

impl fmt::Display for TolIterator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<iterator>")
    }
}
