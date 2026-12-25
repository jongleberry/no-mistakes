use super::evaluate::{has_reportable_shape, offenders_with_views, variant_offenders_with_views};
use super::options::{BodyPolicy, CompiledOptions};
use super::view_bounds::ViewBounds;
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlBoundItemKind, SqlBoundKind, SqlBoundQuery, SqlBranchJudgment,
    SqlResidualReason, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statements::project_bounds;

pub fn verdict_checks(opts: &CompiledOptions) -> Vec<String> {
    opts.statements
        .iter()
        .map(|kind| kind_name(*kind).to_string())
        .collect()
}

pub fn judge_statement(
    check: &str,
    statement: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> SqlBranchJudgment {
    let mut unknown_relation = false;
    for bound in project_bounds(statement, catalog).iter().filter(|bound| {
        kind_name(bound.kind) == check
            && (bound.body.is_none() || opts.materialized_bodies == BodyPolicy::Report)
    }) {
        if has_unknown_relation(&bound.query, catalog, views) {
            unknown_relation = true;
        }
        let evaluate = if statement.variant_locations.is_some() {
            variant_offenders_with_views
        } else {
            offenders_with_views
        };
        if evaluate(bound, catalog, views)
            .iter()
            .any(|offender| !opts.allow.contains(&offender.object.to_string()))
        {
            // A later LIMIT or key predicate could bound a partial statement.
            return SqlBranchJudgment::violation(false);
        }
    }
    if unknown_relation {
        SqlBranchJudgment::abstain(SqlResidualReason::UnknownRelation)
    } else {
        SqlBranchJudgment::clear()
    }
}

pub fn has_unknown_relation(
    query: &SqlBoundQuery,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> bool {
    query.items.iter().any(|item| match &item.kind {
        SqlBoundItemKind::Table(name) => {
            catalog.bounded_relation(name).is_none()
                && catalog.builtin_relation(name).is_none()
                && views.get(name, catalog).is_none()
                && !has_reportable_shape(catalog, name)
        }
        SqlBoundItemKind::Query(inner) => has_unknown_relation(inner, catalog, views),
        _ => false,
    })
}

fn kind_name(kind: SqlBoundKind) -> &'static str {
    match kind {
        SqlBoundKind::Select => "select",
        SqlBoundKind::Update => "update",
        SqlBoundKind::Delete => "delete",
    }
}

#[cfg(test)]
mod tests;
