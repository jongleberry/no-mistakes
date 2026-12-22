//! An exported `as const` object literal whose values are static string literals
//! (or nested object literals of the same shape).
//!
//! Importers index it by a finite literal-union parameter; the projection pass
//! walks the recorded path and splices one SQL string per union member.

use super::summary::SiteArg;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstRecordValue {
    Text(String),
    Object(BTreeMap<String, ConstRecordValue>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedConstRecord {
    pub fields: BTreeMap<String, ConstRecordValue>,
    pub line: u32,
}

impl ExportedConstRecord {
    /// Walks `args` (each a `SiteArg::Literal` key segment) and returns the
    /// leaf string value. Returns `None` if the path is empty, any segment is
    /// missing, or the target is still an object rather than a string.
    pub fn lookup(&self, args: &[SiteArg]) -> Option<&str> {
        let (first, rest) = args.split_first()?;
        let SiteArg::Literal(key) = first else {
            return None;
        };
        let mut current = self.fields.get(key.text.as_str())?;
        for segment in rest {
            let SiteArg::Literal(key) = segment else {
                return None;
            };
            let ConstRecordValue::Object(fields) = current else {
                return None;
            };
            current = fields.get(key.text.as_str())?;
        }
        match current {
            ConstRecordValue::Text(text) => Some(text.as_str()),
            ConstRecordValue::Object(_) => None,
        }
    }
}
