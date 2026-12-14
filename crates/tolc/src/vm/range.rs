//! Range values (`0..6`, `0..=6`).

use std::fmt;

/// An integer range with an optional step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub start: i64,
    pub end: i64,
    pub inclusive: bool,
    pub step: i64,
}

impl Range {
    pub fn new(start: i64, end: i64, inclusive: bool) -> Self {
        Self {
            start,
            end,
            inclusive,
            step: 1,
        }
    }

    pub fn with_step(self, step: i64) -> Self {
        Self { step, ..self }
    }

    /// Whether `current` is past the end of the range.
    pub fn is_done(&self, current: i64) -> bool {
        if self.step == 0 {
            return true;
        }
        if self.step > 0 {
            if self.inclusive {
                current > self.end
            } else {
                current >= self.end
            }
        } else if self.inclusive {
            current < self.end
        } else {
            current <= self.end
        }
    }
}

impl fmt::Display for Range {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let dots = if self.inclusive { "..=" } else { ".." };
        write!(f, "{}{dots}{}", self.start, self.end)
    }
}
