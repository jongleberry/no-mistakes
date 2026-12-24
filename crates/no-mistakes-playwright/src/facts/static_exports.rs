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

/// The strings one export is worth for each way of reading it.
#[derive(Clone, Default)]
pub struct StaticExport {
    pub value: Vec<String>,
    pub members: FxHashMap<String, Vec<String>>,
    pub all_members: Vec<String>,
    pub returns: Vec<String>,
}

impl StaticExport {
    pub fn is_empty(&self) -> bool {
        self.value.is_empty() && self.all_members.is_empty() && self.returns.is_empty()
    }

    pub fn values(&self, access: &Access) -> &[String] {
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

    pub fn values(&self, exported_name: &str, access: &Access) -> &[String] {
        self.exports
            .get(exported_name)
            .map(|export| export.values(access))
            .unwrap_or_default()
    }
}
