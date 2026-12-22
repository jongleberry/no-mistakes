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

/// An imported record value or member that left its expression or was written.
///
/// Resolved by `(origin, local)` during projection: `path: None` always poisons
/// the record; `path: Some(segments)` poisons it unless the path resolves to a
/// string leaf.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportedRecordEscape {
    pub local: String,
    pub member: Option<String>,
    pub path: Option<Vec<String>>,
}

impl ExportedConstRecord {
    /// Walks `args` (each a `SiteArg::Literal` key segment) and returns the
    /// leaf string value.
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

    /// Walks string path segments and returns the leaf string value, or `None`
    /// if the path is empty, missing, or still an object.
    pub fn lookup_path(&self, path: &[String]) -> Option<&str> {
        let (first, rest) = path.split_first()?;
        let mut current = self.fields.get(first.as_str())?;
        for segment in rest {
            let ConstRecordValue::Object(fields) = current else {
                return None;
            };
            current = fields.get(segment.as_str())?;
        }
        match current {
            ConstRecordValue::Text(text) => Some(text.as_str()),
            ConstRecordValue::Object(_) => None,
        }
    }
}
