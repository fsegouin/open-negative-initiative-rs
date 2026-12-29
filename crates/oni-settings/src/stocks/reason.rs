//! Why a stock's or a paper's file is refused: typed, for the host to say it in the reader's language, with the exact
//! words for the log.

use std::fmt;
use std::ops::Deref;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Why {
    /// Not JSON, or cut short, from this line.
    NotJson { line: usize },
    LaterFormat,
    Missing { field: String },
    Unknown { field: String },
    /// A value of the wrong kind on this line.
    Value { line: usize },
    Key { key: String },
    Text { field: String },
    Canister { file: String },
    EmptyMean,
    Reference,
    /// It stands for the shipped file and leaves out a key of it.
    Dropped { key: String },
    Taken { key: String, file: String },
    Twice { key: String },
    /// It names what no file defines.
    Undefined { key: String },
    NoReference { key: String },
    Mean { key: String },
    /// The numbers of a film's profile or of a paper's look do not read.
    Profile { key: String },
    Look,
}

/// A refusal's cause and its exact words, which it reads as.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reason {
    pub why: Why,
    words: String,
}

impl Reason {
    pub fn new(why: Why, words: impl Into<String>) -> Reason {
        Reason { why, words: words.into() }
    }
}

impl Default for Reason {
    fn default() -> Reason {
        Reason::new(Why::NotJson { line: 0 }, "")
    }
}

impl Deref for Reason {
    type Target = str;

    fn deref(&self) -> &str {
        &self.words
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.words)
    }
}

impl From<Reason> for String {
    fn from(reason: Reason) -> String {
        reason.words
    }
}

impl From<serde_json::Error> for Reason {
    fn from(e: serde_json::Error) -> Reason {
        let words = e.to_string();
        let field = |before: &str| words.strip_prefix(before)?.split('`').next().map(str::to_owned);
        let why = if !e.is_data() {
            Why::NotJson { line: e.line() }
        } else if let Some(field) = field("missing field `") {
            Why::Missing { field }
        } else if let Some(field) = field("unknown field `") {
            Why::Unknown { field }
        } else {
            Why::Value { line: e.line() }
        };
        Reason { why, words }
    }
}
