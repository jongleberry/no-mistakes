use super::{
    compile::{Compiled, CompiledEntry},
    text::{mismatch_text, policy_text, Policy},
    RULE_ID,
};
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct RawColumn {
    pub(super) table: String,
    pub(super) column: String,
    pub(super) line: usize,
    pub(super) policy: Policy,
}

pub(super) struct StaleContext<'a> {
    pub(super) raw: &'a BTreeMap<String, RawColumn>,
    pub(super) unresolved: &'a BTreeSet<String>,
    pub(super) unknown_ids: &'a BTreeSet<String>,
    pub(super) unresolved_shared_pks: &'a BTreeSet<String>,
    pub(super) unresolved_composite_pks: &'a BTreeSet<String>,
    pub(super) used_name_patterns: &'a [bool],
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
    mismatches: &BTreeMap<String, Option<String>>,
    unresolved: &BTreeSet<String>,
    path: &str,
    audit_allowances: bool,
) -> Vec<RuleFinding> {
    let mut out = Vec::new();
    for (object, detail) in mismatches {
        if !matches_any(&compiled.opaque_ids, object) {
            let column = &raw[object];
            let mut finding = catalog_finding(
                RULE_ID,
                path,
                &column_ref(&column.table, &column.column),
                &mismatch_text(object, detail.as_deref()),
            );
            finding.line = column.line;
            out.push(finding);
        }
    }
    if audit_allowances {
        for (index, entry) in compiled.aliases.iter().enumerate() {
            let unresolved_match = unresolved.iter().any(|object| entry.matches_object(object));
            let shaped_match = shaped.iter().any(|object| entry.matches_object(object));
            let reported_mismatch = mismatches.keys().any(|object| {
                entry.matches_object(object) && !matches_any(&compiled.opaque_ids, object)
            });
            if !unresolved_match && !shaped_match && !reported_mismatch {
                out.push(
                    compiled
                        .config
                        .stale(RULE_ID, "aliases", index, entry.label()),
                );
            }
        }
    }
    out
}

pub(super) fn stale_findings(compiled: &Compiled, ctx: &StaleContext<'_>) -> Vec<RuleFinding> {
    let mut out = stale_entries(
        compiled,
        "opaqueIds",
        &compiled.opaque_ids,
        ctx.raw,
        ctx.unknown_ids,
        |policy| matches!(policy, Policy::Identifier(_)),
    );
    out.extend(stale_entries(
        compiled,
        "opaqueJson",
        &compiled.opaque_json,
        ctx.raw,
        ctx.unresolved,
        |policy| matches!(policy, Policy::Json(_)),
    ));
    out.extend(stale_entries(
        compiled,
        "sharedPrimaryKeys",
        &compiled.shared_primary_keys,
        ctx.raw,
        ctx.unresolved_shared_pks,
        |policy| matches!(policy, Policy::SharedPrimaryKey),
    ));
    out.extend(stale_entries(
        compiled,
        "compositePrimaryKeys",
        &compiled.composite_primary_keys,
        ctx.raw,
        ctx.unresolved_composite_pks,
        |policy| matches!(policy, Policy::CompositePrimaryKey { .. }),
    ));
    for (index, (pattern, used)) in compiled
        .encoded_name_patterns
        .iter()
        .zip(ctx.used_name_patterns)
        .enumerate()
    {
        if !used {
            let option = "encodedIdNamePatterns";
            out.push(compiled.config.stale(RULE_ID, option, index, &pattern.raw));
        }
    }
    out
}

fn stale_entries(
    compiled: &Compiled,
    list: &str,
    entries: &[CompiledEntry],
    raw: &BTreeMap<String, RawColumn>,
    unresolved: &BTreeSet<String>,
    matches: impl Fn(&Policy) -> bool,
) -> Vec<RuleFinding> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            !unresolved.iter().any(|object| entry.matches_object(object))
                && !raw
                    .iter()
                    .any(|(object, column)| entry.matches_object(object) && matches(&column.policy))
        })
        .map(|(index, entry)| compiled.config.stale(RULE_ID, list, index, entry.label()))
        .collect()
}

pub(super) fn object_key(table: &str, column: &str) -> String {
    column_ref(table, column).to_string()
}

fn matches_any(entries: &[CompiledEntry], object: &str) -> bool {
    entries.iter().any(|entry| entry.matches_object(object))
}

fn excused(compiled: &Compiled, object: &str, policy: &Policy, shaped: &BTreeSet<String>) -> bool {
    match policy {
        Policy::Identifier(_) => {
            matches_any(&compiled.opaque_ids, object) || shaped.contains(object)
        }
        Policy::SharedPrimaryKey => matches_any(&compiled.shared_primary_keys, object),
        Policy::CompositePrimaryKey { .. } => matches_any(&compiled.composite_primary_keys, object),
        Policy::Json(_) => matches_any(&compiled.opaque_json, object),
        Policy::UuidArray | Policy::Unknown(_) => false,
    }
}

fn policy_finding(path: &str, column: &RawColumn, custom: Option<&str>) -> RuleFinding {
    let mut finding = catalog_finding(
        RULE_ID,
        path,
        &column_ref(&column.table, &column.column),
        &policy_text(&column.policy),
    );
    finding.message = with_message(custom, finding.message);
    finding.line = column.line;
    finding
}

fn column_ref(table: &str, column: &str) -> CatalogObjectRef {
    CatalogObjectRef::Column {
        table: table.to_string(),
        column: column.to_string(),
    }
}
