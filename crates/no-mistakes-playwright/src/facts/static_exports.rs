use no_mistakes_ts_analysis::playwright_selectors::{Certainty, Origin};
use no_mistakes_ts_facts::fx::FxHashMap;
use serde::{Deserialize, Serialize};

/// How an importer reads a name: itself, one member, any member, or a call.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
pub enum Access {
    Value,
    Member(String),
    Members,
    Call,
}

/// One string an expression can be.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StaticValue {
    pub text: String,
    /// Set when it is one of several results of a call or a computed member.
    pub origin: Option<Origin>,
    pub certainty: Certainty,
    /// Deferred imports that the same call may return. Without a value for each
    /// of them, the call may give something that could not be read.
    pub needs: Vec<String>,
}

impl StaticValue {
    pub fn plain(text: String) -> Self {
        Self {
            text,
            origin: None,
            certainty: Certainty::Sure,
            needs: Vec::new(),
        }
    }

    pub fn at_most(mut self, certainty: Certainty) -> Self {
        self.certainty = self.certainty.max(certainty);
        self
    }
}

impl PartialEq<&str> for StaticValue {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

/// The strings one export is worth for each way of reading it.
#[derive(Clone, Default)]
pub struct StaticExport {
    pub value: Vec<StaticValue>,
    pub members: FxHashMap<String, Vec<StaticValue>>,
    pub all_members: Vec<StaticValue>,
    pub returns: Vec<StaticValue>,
}

impl StaticExport {
    pub fn is_empty(&self) -> bool {
        self.value.is_empty()
            && self.members.values().all(Vec::is_empty)
            && self.all_members.is_empty()
            && self.returns.is_empty()
    }

    pub fn values(&self, access: &Access) -> &[StaticValue] {
        match access {
            Access::Value => &self.value,
            Access::Member(key) => self.members.get(key).map(Vec::as_slice).unwrap_or_default(),
            Access::Members => &self.all_members,
            Access::Call => &self.returns,
        }
    }
}

/// Exports of one file by exported name; the default export is `default`.
#[derive(Clone, Default)]
pub struct StaticExportValues {
    pub exports: FxHashMap<String, StaticExport>,
}

impl StaticExportValues {
    pub fn insert(&mut self, name: &str, export: StaticExport) {
        if !export.is_empty() {
            self.exports.insert(name.to_string(), export);
        }
    }

    pub fn values(&self, exported_name: &str, access: &Access) -> &[StaticValue] {
        self.exports
            .get(exported_name)
            .map(|export| export.values(access))
            .unwrap_or_default()
    }
}
