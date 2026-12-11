use super::{
    compile::Compiled,
    text::{mismatch_text, policy_text, stale_message},
    types::Policy,
    RULE_ID,
};
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct RawColumn {
    pub(super) table: String,
    pub(super) column: String,
    pub(super) line: usize,
    pub(super) policy: Policy,
}

pub(super) fn policy_findings(
    compiled: &Compiled,
    raw: &BTreeMap<String, RawColumn>,
    shaped: &BTreeSet<String>,
    path: &str,
) -> Vec<RuleFinding> {
    raw.iter()
        .filter(|(object, column)| !excused(compiled, object, &column.policy, shaped))
        .map(|(_, column)| policy_finding(path, column, compiled.message.as_deref()))
        .collect()
}

pub(super) fn alias_findings(
    compiled: &Compiled,
    raw: &BTreeMap<String, RawColumn>,
    shaped: &BTreeSet<String>,
    unresolved: &BTreeSet<String>,
    path: &str,
    audit_allowances: bool,
) -> Vec<RuleFinding> {
    compiled
        .aliases
        .iter()
        .filter(|object| !shaped.contains(*object) && !unresolved.contains(*object))
        .filter_map(|object| alias_finding(compiled, raw, path, object, audit_allowances))
        .collect()
}

pub(super) fn stale_entries(
    list: &str,
    entries: &[String],
    raw: &BTreeMap<String, RawColumn>,
    unresolved: &BTreeSet<String>,
    matches: impl Fn(&Policy) -> bool,
    path: &str,
) -> Vec<RuleFinding> {
    entries
        .iter()
        .filter(|object| {
            !unresolved.contains(*object)
                && !raw
                    .get(*object)
                    .is_some_and(|column| matches(&column.policy))
        })
        .map(|object| stale_finding(path, list, object))
        .collect()
}

pub(super) fn object_key(table: &str, column: &str) -> String {
    column_ref(table, column).to_string()
}

fn excused(compiled: &Compiled, object: &str, policy: &Policy, shaped: &BTreeSet<String>) -> bool {
    match policy {
        Policy::Identifier(_) => {
            compiled.opaque_ids.iter().any(|entry| entry == object) || shaped.contains(object)
        }
        Policy::Json(_) => compiled.opaque_json.iter().any(|entry| entry == object),
        Policy::UuidArray | Policy::Unknown(_) => false,
    }
}

fn policy_finding(path: &str, column: &RawColumn, custom: Option<&str>) -> RuleFinding {
    let mut finding = catalog_finding(
        RULE_ID,
        path,
        &column_ref(&column.table, &column.column),
        &policy_text(&column.policy, custom),
    );
    finding.line = column.line;
    finding
}

fn alias_finding(
    compiled: &Compiled,
    raw: &BTreeMap<String, RawColumn>,
    path: &str,
    object: &str,
    audit_allowances: bool,
) -> Option<RuleFinding> {
    let still_reported = raw.get(object).is_some_and(|column| {
        matches!(column.policy, Policy::Identifier(_))
            && !compiled.opaque_ids.iter().any(|entry| entry == object)
    });
    if !still_reported {
        return audit_allowances.then(|| stale_finding(path, "aliases", object));
    }
    let column = &raw[object];
    let mut finding = catalog_finding(
        RULE_ID,
        path,
        &column_ref(&column.table, &column.column),
        &mismatch_text(object),
    );
    finding.line = column.line;
    Some(finding)
}

fn stale_finding(path: &str, list: &str, object: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: path.to_string(),
        line: 1,
        message: stale_message(path, list, object),
        import: None,
        target: Some(object.to_string()),
    }
}

fn column_ref(table: &str, column: &str) -> CatalogObjectRef {
    CatalogObjectRef::Column {
        table: table.to_string(),
        column: column.to_string(),
    }
}
