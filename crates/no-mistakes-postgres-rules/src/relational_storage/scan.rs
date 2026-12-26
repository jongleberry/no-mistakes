use super::{
    alias::{self, check_aliases},
    compile::Compiled,
    findings::{self, RawColumn, StaleContext},
    identifier::{self, resolve_identifier_policy},
    text::Policy,
    types,
};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct ScanState {
    raw: BTreeMap<String, RawColumn>,
    unresolved: BTreeSet<String>,
    unknown_ids: BTreeSet<String>,
    pub(super) unresolved_shared_pks: BTreeSet<String>,
    pub(super) unresolved_composite_pks: BTreeSet<String>,
    used_name_patterns: Vec<bool>,
}

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog, path: &str) -> Vec<RuleFinding> {
    let path = no_mistakes_invocation::RepoPath::slash_portable_display(std::path::Path::new(path));
    let state = raw_columns(compiled, catalog);
    let (shaped, mismatches) = check_aliases(compiled, catalog, &state.raw);
    let audit_aliases = [
        Category::Columns,
        Category::Constraints,
        Category::Partitions,
    ]
    .into_iter()
    .all(|category| catalog.shape_inventory_complete(category));
    let mut findings = findings::policy_findings(compiled, &state.raw, &shaped, &path);
    findings.extend(findings::alias_findings(
        compiled,
        &state.raw,
        &shaped,
        &mismatches,
        &state.unknown_ids,
        &path,
        audit_aliases,
    ));
    if catalog.can_audit_relation_allowances()
        || catalog.can_audit_column_allowances()
        || catalog.can_audit_shape_inventory_allowances()
    {
        findings.extend(findings::stale_findings(
            compiled,
            &StaleContext {
                raw: &state.raw,
                unresolved: &state.unresolved,
                unknown_ids: &state.unknown_ids,
                unresolved_shared_pks: &state.unresolved_shared_pks,
                unresolved_composite_pks: &state.unresolved_composite_pks,
                used_name_patterns: &state.used_name_patterns,
            },
        ));
    }
    if let Some(message) = compiled.message.as_deref() {
        for finding in &mut findings {
            finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
        }
    }
    sort_findings(&mut findings);
    findings
}

fn raw_columns(compiled: &Compiled, catalog: &SchemaCatalog) -> ScanState {
    let enums = types::enum_keys(catalog);
    let mut state = ScanState {
        raw: BTreeMap::new(),
        unresolved: BTreeSet::new(),
        unknown_ids: BTreeSet::new(),
        unresolved_shared_pks: BTreeSet::new(),
        unresolved_composite_pks: BTreeSet::new(),
        used_name_patterns: vec![false; compiled.encoded_name_patterns.len()],
    };
    for table in catalog.logical_tables() {
        for column in &table.columns {
            scan_column(compiled, catalog, &enums, table, column, &mut state);
        }
    }
    state
}

fn scan_column(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    enums: &BTreeSet<String>,
    table: &CatalogTable,
    column: &CatalogColumn,
    state: &mut ScanState,
) {
    let object = findings::object_key(&table.name, &column.name);
    if !catalog.shape_column_type_known(&table.name, &column.name) {
        if !alias::is_primary_key(table, &column.name) {
            state.unknown_ids.insert(object.clone());
        } else if compiled.check_shared_primary_keys
            && alias::is_sole_primary_key(table, &column.name)
        {
            state.unresolved_shared_pks.insert(object.clone());
        }
        identifier::defer_composite(compiled, catalog, table, column, &object, state);
        mark_name_patterns(compiled, &column.name, &mut state.used_name_patterns);
        state.unresolved.insert(object);
        return;
    }
    let name_matched_text = types::is_scalar_text(&column.data_type)
        && mark_name_patterns(compiled, &column.name, &mut state.used_name_patterns);
    let policy = match types::classify(
        &column.data_type,
        &compiled.allowed,
        &compiled.encoded,
        enums,
    ) {
        Some(Policy::Json(_)) if !compiled.check_json => None,
        Some(policy) => Some(policy),
        None if name_matched_text => Some(Policy::Identifier(
            types::type_shape(&column.data_type).element,
        )),
        None => None,
    };
    let Some(policy) = policy.and_then(|p| {
        resolve_identifier_policy(compiled, catalog, table, column, &object, p, state)
    }) else {
        return;
    };
    state.raw.insert(
        object,
        RawColumn {
            table: table.name.clone(),
            column: column.name.clone(),
            line: catalog.column_line(&table.name, &column.name),
            policy,
        },
    );
}

fn mark_name_patterns(compiled: &Compiled, column_name: &str, used: &mut [bool]) -> bool {
    let mut matched = false;
    for (slot, pattern) in used.iter_mut().zip(&compiled.encoded_name_patterns) {
        if pattern.regex.is_match(column_name) {
            *slot = true;
            matched = true;
        }
    }
    matched
}
