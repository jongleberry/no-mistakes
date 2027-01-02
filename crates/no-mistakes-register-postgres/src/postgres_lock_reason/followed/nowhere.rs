use super::super::options::CompiledOptions;
use crate::postgres::embedded::walk::inventory_helpers::InventoryHelperCall;
use crate::postgres::statement_facts::SqlLocationDemand;
use crate::postgres::statements::StatementPolicySources;
use crate::postgres::EmbeddedSqlFileFacts;
use crate::postgres_lock_inventory::scan::gaps::helper_call_statements;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_postgres_rules::lock_reason::{statement_is_judged, TypeScriptFile};
use std::path::Path;

/// Whether SQL a followed helper runs is read by no check of this rule.
pub(super) fn judged_nowhere(
    options: &CompiledOptions,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    scanned: &FxHashSet<&Path>,
    helper: &InventoryHelperCall,
    fragments: &no_mistakes_postgres_rules::lock_reason::FragmentReasons,
) -> bool {
    // With no executor call around it in the helper's file, nothing checks this
    // SQL there. A file outside the rule's scope was left out on purpose.
    if helper.origin_file.is_some() || !scanned.contains(helper.sql_file.as_path()) {
        return false;
    }
    // A lock could hide in an alternative that was cut off.
    if helper.call.is_unanalyzable() {
        return true;
    }
    if !helper_call_statements(std::slice::from_ref(&helper.call))
        .iter()
        .any(|statement| statement_is_judged(&options.policy(), statement))
    {
        return false;
    }
    let Some(file) = facts
        .prepared()
        .ts
        .get(helper.sql_file.as_path())
        .filter(|file| file.parse_error.is_none())
    else {
        return true;
    };
    let Ok(embedded) = facts.embedded_sql(helper.sql_file.as_path(), &options.embedded) else {
        return true;
    };
    let Some(orig) = embedded.inventory_helpers.queries.get(&helper.sql_span) else {
        return true;
    };
    let mut all = std::collections::BTreeMap::new();
    for (&span, call) in embedded.call_spans.iter().zip(&embedded.calls) {
        all.insert(span, call.clone());
    }
    for (&span, call) in &embedded.inventory_helpers.queries {
        all.entry(span).or_insert_with(|| call.clone());
    }
    all.insert(helper.sql_span, orig.clone());
    let (call_spans, calls): (Vec<_>, Vec<_>) = all.into_iter().unzip();
    let tmp = EmbeddedSqlFileFacts {
        path: helper.sql_file.clone(),
        calls,
        call_spans,
        ..Default::default()
    };
    let policy_sources = StatementPolicySources {
        collect_lock_inventory: true,
        ..Default::default()
    };
    let statements = no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_policy(
        &tmp,
        false,
        false,
        SqlLocationDemand::Full,
        policy_sources,
    );
    let postgres = file.postgres();
    let input = TypeScriptFile {
        fragments,
        path: helper.sql_file.as_path(),
        sources,
        syntax: postgres.lock_reason_syntax.as_ref(),
        spans: &embedded.source_comment_spans,
        embedded: None,
        followed: None,
    };
    let outcome = input.check_calls(
        &options.policy(),
        "",
        &tmp.calls,
        &tmp.call_spans,
        &statements,
        Some(helper.sql_span),
    );
    !outcome.findings.is_empty()
        || !outcome.reported.is_empty()
        || !outcome.unmarked.is_empty()
        || !outcome.unanalyzable.is_empty()
        || !outcome.rule_local_gaps.is_empty()
}
