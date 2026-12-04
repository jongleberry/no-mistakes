use super::{finding::message, StarPolicy};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlBranchJudgment, SqlStatementFileFacts};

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
    let mut unknown_relation = false;
    for star in stars {
        if opts.allows_whole_row(star.within_function.as_deref()) {
            continue;
        }
        let listed = opts
            .relations
            .iter()
            .any(|relation| relation.eq_ignore_ascii_case(&star.relation));
        if !listed && catalog.relation(&star.relation).is_none() {
            unknown_relation = true;
            continue;
        }
        let (kind, verb) = if check == "select-star" {
            ("SELECT *", "reads")
        } else {
            ("RETURNING *", "returns")
        };
        if message(kind, verb, star, opts, catalog).is_some() {
            return SqlBranchJudgment::violation(true);
        }
    }
    if unknown_relation {
        SqlBranchJudgment::abstain("unknown-relation")
    } else {
        SqlBranchJudgment::clear()
    }
}
