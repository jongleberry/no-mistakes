use super::{
    alias::{self, check_aliases},
    alias_sql::has_uuid_generator,
    compile::Compiled,
    findings::{self, RawColumn, StaleContext},
    types::{self, Policy},
};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};

struct ScanState {
    raw: BTreeMap<String, RawColumn>,
    unresolved: BTreeSet<String>,
    unknown_ids: BTreeSet<String>,
    unresolved_shared_pks: BTreeSet<String>,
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
                used_name_patterns: &state.used_name_patterns,
            },
            &path,
        ));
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

fn resolve_identifier_policy(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &CatalogColumn,
    object: &str,
    policy: Policy,
    state: &mut ScanState,
) -> Option<Policy> {
    if !matches!(policy, Policy::Identifier(_)) {
        return Some(policy);
    }
    if compiled.check_shared_primary_keys
        && alias::is_sole_primary_key(table, &column.name)
        && types::is_scalar_uuid(&column.data_type)
    {
        if constraints_uncertain(catalog, table, column) {
            state.unresolved_shared_pks.insert(object.to_string());
            return None;
        }
        return (!alias::is_foreign_key(table, &column.name) && !has_uuid_generator(column))
            .then_some(Policy::SharedPrimaryKey);
    }
    let exempt = constraints_uncertain(catalog, table, column)
        || alias::is_identity(&column.identity)
        || alias::is_primary_key(table, &column.name)
        || alias::is_foreign_key(table, &column.name);
    (!exempt).then_some(policy)
}

fn constraints_uncertain(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &CatalogColumn,
) -> bool {
    !catalog.shape_category_known(&table.name, Category::Constraints)
        || catalog
            .skipped()
            .dropped_foreign_key(&table.name, &column.name)
        || catalog
            .skipped()
            .dropped_primary_key_column(&table.name, &column.name)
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
