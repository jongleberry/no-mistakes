use no_mistakes_ts_analysis::playwright_selectors::{Certainty, Origin};
use no_mistakes_ts_facts::fx::FxHashMap;
use serde::{Deserialize, Serialize};

/// How an importer reads a name: itself, one member, any member, or a call.
/// `Key` is one member in brackets. When the object hides what that member
/// holds, it may be any of them.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
pub enum Access {
    Value,
    Member(String),
    Key(String),
    Members,
    Call,
}

/// One string an expression can be.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StaticValue {
    /// A readable JSX alternative need not be the ID a locator always uses.
    pub conditional: bool,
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
            conditional: false,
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
    /// Canonical declaration shared by named and default exports of a map.
    pub map_binding: Option<String>,
    pub value: Vec<StaticValue>,
    /// Bracket reads on accessor maps still consider every literal member.
    pub(crate) has_accessor: bool,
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
            Access::Member(key) | Access::Key(key) => {
                self.members.get(key).map(Vec::as_slice).unwrap_or_default()
            }
            Access::Members => &self.all_members,
            Access::Call => &self.returns,
        }
    }
}

/// Marks every string of an object as what one hidden member may hold. Reads of
/// the same key are one evaluation.
pub fn hidden_member(values: &mut [StaticValue], object: &str, key: &str) {
    for value in values {
        value.certainty = value.certainty.max(Certainty::Partial);
        let origin = value.origin.get_or_insert_with(|| Origin {
            source: object.to_string(),
            site: String::new(),
        });
        origin.site = format!("{object}[{key}]");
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

    /// What an importer reads, also when a key names a member that is hidden.
    pub fn read(&self, exported_name: &str, access: &Access) -> Vec<StaticValue> {
        if let (Access::Key(key), Some(export)) = (access, self.exports.get(exported_name)) {
            if export.has_accessor || !export.members.contains_key(key) {
                let mut any = export.all_members.clone();
                let object = any.iter().find_map(|value| value.origin.as_ref());
                let object = object.map_or_else(String::new, |origin| origin.source.clone());
                hidden_member(&mut any, &object, key);
                return any;
            }
        }
        self.values(exported_name, access).to_vec()
    }

    pub fn values(&self, exported_name: &str, access: &Access) -> &[StaticValue] {
        self.exports
            .get(exported_name)
            .map(|export| export.values(access))
            .unwrap_or_default()
    }
}
