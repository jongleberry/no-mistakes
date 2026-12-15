mod resolution;

use crate::{
    CategoryCoverage, SchemaCoverageCategory as Category, SchemaRelationKind, SchemaState,
};
pub use resolution::{exact_routines_covered, supplement_resolution, Resolution};
use std::collections::BTreeSet;

pub struct ReplayGap {
    pub file: String,
    pub line: usize,
    pub reason: String,
    pub view_kind: Option<&'static str>,
    pub category: Category,
    pub routine_applies: Option<bool>,
    pub ordering_partial: bool,
    pub routine_only: bool,
}

fn view_comment_kind(kind: SchemaRelationKind, category: Category) -> Option<&'static str> {
    match (category, kind) {
        (Category::TableComments, SchemaRelationKind::View) => Some("view"),
        (Category::TableComments, SchemaRelationKind::MaterializedView) => {
            Some("materialized-view")
        }
        _ => None,
    }
}

pub fn unresolved(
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

pub fn unresolved_in(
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
                let view_kind = statement
                    .view_kind
                    .and_then(|kind| view_comment_kind(kind, category));
                routine_flagged |= routine_applies == Some(true);
                gaps.insert((
                    statement.file.as_str(),
                    statement.line,
                    statement.reason.as_str(),
                    (category, view_kind),
                    routine_applies,
                    resolution == Resolution::OrderingPartial,
                    false,
                ));
            }
        }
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
                    let view_kind = view_comment_kind(relation.kind, category);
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
            |(
                file,
                line,
                reason,
                (category, view_kind),
                routine_applies,
                ordering_partial,
                routine_only,
            )| ReplayGap {
                file: file.to_owned(),
                line,
                reason: reason.to_owned(),
                category,
                view_kind,
                routine_applies,
                ordering_partial,
                routine_only,
            },
        )
        .collect()
}

#[cfg(test)]
mod tests;
