use super::{
    finding::{
        matches_configured_relation, relation_message, relation_width, width_straddles_limit,
    },
    resolve::{resolve_star_target, ResolvedStarTarget},
    StarPolicy,
};
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlBranchJudgment, SqlResidualReason, SqlStatementFileFacts,
};

pub fn judge(
    check: &str,
    statement: &SqlStatementFileFacts,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> SqlBranchJudgment {
    let stars = match check {
        "select-star" => statement
            .selects
            .iter()
            .flat_map(|select| &select.star_projections)
            .collect::<Vec<_>>(),
        _ => statement.returning_stars.iter().collect(),
    };
    let (kind, verb) = if check == "select-star" {
        ("SELECT *", "reads")
    } else {
        ("RETURNING *", "returns")
    };
    let mut unknown_relation = false;
    let mut unknown_width = false;
    let mut unknown_row_wildcard = false;
    for star in stars {
        if opts.allows_whole_row(star.within_function.as_deref()) {
            continue;
        }
        let relation = match resolve_star_target(star, kind, opts, catalog) {
            ResolvedStarTarget::NonTableColumn => continue,
            ResolvedStarTarget::Uncertain(_) => {
                unknown_row_wildcard = true;
                continue;
            }
            ResolvedStarTarget::Relation(rel) => rel,
        };
        let listed = opts
            .relations
            .iter()
            .any(|configured| matches_configured_relation(configured, &relation));
        if !listed {
            let Some((min, max)) = relation_width(catalog, &relation) else {
                unknown_relation = true;
                continue;
            };
            unknown_width |= width_straddles_limit(min, max, opts.max_columns);
        }
        if relation_message(kind, verb, &relation, opts, catalog).is_some() {
            return SqlBranchJudgment::violation(true);
        }
    }
    if unknown_row_wildcard {
        SqlBranchJudgment::abstain(SqlResidualReason::UnknownRowWildcard)
    } else if unknown_relation {
        SqlBranchJudgment::abstain(SqlResidualReason::UnknownRelation)
    } else if unknown_width {
        SqlBranchJudgment::abstain(SqlResidualReason::UnknownRelationWidth)
    } else {
        SqlBranchJudgment::clear()
    }
}
