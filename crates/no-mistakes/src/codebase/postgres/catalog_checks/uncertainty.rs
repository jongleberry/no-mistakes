use super::SchemaState;
use no_mistakes_postgres_engine::{CategoryCoverage, SchemaCoverageCategory as Category};
use std::collections::BTreeSet;

mod finding;
pub(super) use finding::{finding, ReplayGap};

/// Ordering coverage proves column names and types but never comments or enum
/// definitions. A gap covered only by that partial evidence stays a gap for
/// rules whose checks need the unproven facets.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Resolution {
    Full,
    OrderingPartial,
    Unresolved,
}

impl From<bool> for Resolution {
    fn from(resolved: bool) -> Self {
        if resolved {
            Resolution::Full
        } else {
            Resolution::Unresolved
        }
    }
}

/// A statement whose only uncertainty is the final definition of exactly
/// these routines resolves when catalog evidence carries each one; unbounded
/// mutations and replacements outside the catalog schema never qualify.
pub(super) fn exact_routines_covered(
    exact: Option<&[(no_mistakes_postgres_sql::SchemaFunctionKey, bool)]>,
    covers: impl Fn(&no_mistakes_postgres_sql::SchemaFunctionKey) -> bool,
) -> bool {
    exact.is_some_and(|targets| !targets.is_empty() && targets.iter().all(|(key, _)| covers(key)))
}

/// Strict resolution for supplement-backed projections: exact routine
/// replacement scopes resolve through catalogued definitions, then targeted
/// and completeness evidence apply. A gap scoped to exact routines has no
/// other uncertainty, so relation coverage and object completeness never
/// clear it — only final catalog evidence for those routines does.
pub(super) fn supplement_resolution(
    supplement: &no_mistakes_postgres_engine::catalog::supplement::CatalogSupplement,
    target: Option<&(String, String)>,
    category: Category,
    exact: Option<&[(no_mistakes_postgres_sql::SchemaFunctionKey, bool)]>,
    complete: impl Fn(Category) -> bool,
) -> Resolution {
    if exact.is_some_and(|targets| !targets.is_empty()) {
        return exact_routines_covered(exact, |key| supplement.covers_routine(key)).into();
    }
    (supplement.resolves_category(target, category) || complete(category)).into()
}

pub(super) fn unresolved(
    state: &SchemaState,
    schema: Option<&str>,
    resolved: impl Fn(
        Option<&(String, String)>,
        Category,
        Option<&[(no_mistakes_postgres_sql::SchemaFunctionKey, bool)]>,
    ) -> Resolution,
) -> Vec<ReplayGap> {
    unresolved_in(state, schema, None, resolved)
}

pub(super) fn unresolved_in(
    state: &SchemaState,
    schema: Option<&str>,
    database: Option<&str>,
    resolved: impl Fn(
        Option<&(String, String)>,
        Category,
        Option<&[(no_mistakes_postgres_sql::SchemaFunctionKey, bool)]>,
    ) -> Resolution,
) -> Vec<ReplayGap> {
    let in_scope = |schema_name: &str| {
        schema_name != "pg_temp" && schema.is_none_or(|selected| selected == schema_name)
    };
    let mut gaps = BTreeSet::new();
    for (index, statement) in state.opaque_statements.iter().enumerate() {
        if schema.is_some_and(|name| state.comment_predates_schema(statement, name)) {
            continue;
        }
        let target = statement.target.as_ref();
        let routine_applies = state.opaque_routine_applies_in(index, schema, database);
        if target.is_some_and(|(schema, _)| !in_scope(schema)) && routine_applies != Some(true) {
            continue;
        }
        let exact_routines = state.opaque_exact_routine_targets(index);
        let mut routine_flagged = false;
        for &category in &statement.categories {
            let resolution = resolved(target, category, exact_routines.as_deref());
            if resolution != Resolution::Full {
                routine_flagged |= routine_applies == Some(true);
                gaps.insert((
                    statement.file.as_str(),
                    statement.line,
                    statement.reason.as_str(),
                    (category, None),
                    routine_applies,
                    resolution == Resolution::OrderingPartial,
                    false,
                ));
            }
        }
        // A routine scope without exact targets has no evidence path: relation
        // completeness says nothing about which routine definitions survive, so
        // resolving every relation category must not clear it. A routine-only
        // inventory drop records no relation categories at all, so the loop
        // above emits nothing for it either. Report mode flags the same
        // statements through their routine scope, so strict mode must too — once
        // per statement, skipping statements a relation gap already flags for
        // routine consumers.
        if routine_applies == Some(true) && exact_routines.is_none() && !routine_flagged {
            gaps.insert((
                statement.file.as_str(),
                statement.line,
                statement.reason.as_str(),
                (Category::Columns, None),
                routine_applies,
                false,
                true,
            ));
        }
    }
    // Some replayed statements (for example, CREATE TABLE LIKE) record uncertainty
    // directly on the relation without producing an opaque statement record.
    for (target, relation) in &state.relations {
        if relation.temporary || !in_scope(&target.0) {
            continue;
        }
        let proven_view = relation
            .view
            .as_ref()
            .is_some_and(|view| view.has_proven_definition());
        for category in Category::ALL {
            if proven_view && category != Category::TableComments {
                continue;
            }
            if let CategoryCoverage::Unknown {
                file, line, reason, ..
            } = relation.coverage.category(category)
            {
                let resolution = resolved(Some(target), category, None);
                if resolution != Resolution::Full {
                    let view_kind =
                        super::scope::comment_evidence::view_comment_kind(relation.kind, category);
                    let mut record = |source, line| {
                        gaps.insert((
                            source,
                            line,
                            reason.as_str(),
                            (category, view_kind),
                            None,
                            resolution == Resolution::OrderingPartial,
                            false,
                        ));
                    };
                    record(file.as_str(), *line);
                    if category == Category::ColumnComments {
                        for column in &relation.columns {
                            if let Some(at) = &column.comment_uncertain {
                                record(at.file.as_str(), at.line);
                            }
                        }
                    }
                }
            }
        }
    }
    gaps.into_iter()
        .map(
            |(file, line, reason, evidence, routine_applies, ordering_partial, routine_only)| {
                let (category, view_kind) = evidence;
                ReplayGap {
                    file: file.to_owned(),
                    line,
                    reason: reason.to_owned(),
                    category,
                    view_kind,
                    routine_applies,
                    ordering_partial,
                    routine_only,
                }
            },
        )
        .collect()
}

#[cfg(test)]
mod tests;
