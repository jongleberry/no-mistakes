use crate::codebase::rules::catalog_rule::{catalog_rule_spec, CatalogCoverageRequirement};
use crate::config::v2::schema::RuleDef;
use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(in crate::codebase::postgres::catalog_checks) struct ReplayGap {
    pub(super) file: String,
    pub(super) line: usize,
    pub(super) reason: String,
    pub(super) view_kind: Option<&'static str>,
    pub(super) category: Category,
    pub(super) routine_applies: Option<bool>,
    pub(super) ordering_partial: bool,
    pub(super) routine_only: bool,
}

fn trigger_columns_configured(options: &serde_yaml::Value) -> bool {
    options
        .get("triggerMaintainedColumns")
        .is_some_and(|value| {
            value
                .as_sequence()
                .is_none_or(|columns| !columns.is_empty())
        })
}

fn needs_full_column_evidence(rule: &RuleDef) -> bool {
    if super::super::scope::checks_column_comments(rule) {
        return true;
    }
    rule.rule == "postgres-array-columns"
        && rule
            .options
            .get("allowEnumElements")
            .and_then(serde_yaml::Value::as_bool)
            .unwrap_or(false)
}

pub(in crate::codebase::postgres::catalog_checks) fn finding(
    rule: &RuleDef,
    gap: &ReplayGap,
) -> Option<RuleFinding> {
    if let Some(kind) = gap.view_kind {
        return (rule.rule == "postgres-required-comments"
            && super::super::scope::comment_evidence::checks(rule, kind))
        .then(|| replay_finding(rule, gap));
    }
    if gap.ordering_partial
        && !(gap.category == Category::Columns && needs_full_column_evidence(rule))
    {
        return None;
    }
    // A routine-only gap proves nothing about relation evidence, so only a
    // rule consuming routine evidence may fail on it.
    if gap.routine_only && rule.rule != "postgres-duplicate-function-body" {
        return None;
    }
    if rule.rule == "postgres-duplicate-function-body" {
        return (gap.routine_applies == Some(true)).then(|| replay_finding(rule, gap));
    }
    // Shape rules fail only on gaps in evidence their scan consumes: an opaque
    // index statement cannot change what a column-type check reports.
    if super::super::scope::is_shape_rule(&rule.rule) {
        return super::super::scope::consumed_categories(rule)
            .contains(&gap.category)
            .then(|| replay_finding(rule, gap));
    }
    use CatalogCoverageRequirement::{
        CompleteColumns, CompletePartitions, MigrationObjects, Ordering, QuerySchema, UsableIndexes,
    };
    use Category::{Columns, Constraints, Indexes, Partitions, Triggers};
    // Every rule carrying Complete, LocalColumnsUnlessForeignKeys,
    // CompleteColumnsAndPartitions, or SupplementalKeys coverage is a shape rule
    // and resolves through consumed_categories above, so this match only ever
    // sees the requirements non-shape rules carry. LockProofs needs every
    // category as well, so the all-category fallback is correct for anything
    // the explicit arms do not name.
    let required: &[Category] = match catalog_rule_spec(&rule.rule).coverage {
        Ordering
            if rule.rule == "postgres-no-generated-column-writes"
                && !trigger_columns_configured(&rule.options) =>
        {
            &[Columns]
        }
        Ordering if rule.rule == "postgres-no-generated-column-writes" => &[Columns, Triggers],
        Ordering => &[Columns, Constraints, Indexes, Triggers, Partitions],
        CompleteColumns => &[Columns],
        CompletePartitions => &[Partitions],
        QuerySchema => &[Columns, Constraints, Partitions, Indexes],
        UsableIndexes => &[Indexes],
        MigrationObjects if rule.rule == "postgres-column-requires-trigger" => {
            &[Columns, Triggers, Partitions]
        }
        MigrationObjects => &[Columns, Constraints, Indexes, Partitions],
        _ => &Category::ALL,
    };
    required
        .contains(&gap.category)
        .then(|| replay_finding(rule, gap))
}

fn replay_finding(rule: &RuleDef, gap: &ReplayGap) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: rule.rule.clone(),
        file: gap.file.clone(),
        line: gap.line,
        message: rule.message.clone().unwrap_or_else(|| {
            format!(
                "PostgreSQL schema replay could not verify {}: {}. Use static DDL or supply a catalog with the missing schema evidence.",
                rule.rule, gap.reason
            )
        }),
        import: None,
        target: Some("unanalyzable".into()),
        uncovered_lines: Vec::new(),
    }
}
