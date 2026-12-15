use super::{
    functions, select_findings, statement_shapes, BannedShapes, Evaluator, NOOP_UPSERT,
    SELF_ASSIGNMENT_UPDATE,
};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlBranchJudgment, SqlStatementFileFacts};
pub fn enabled_shapes(shapes: &BannedShapes) -> Vec<String> {
    [
        (
            shapes.constant_materialized_cte,
            super::CONSTANT_MATERIALIZED_CTE,
        ),
        (
            shapes.count_boolean_expression,
            super::COUNT_BOOLEAN_EXPRESSION,
        ),
        (
            shapes.correlated_exists_set_operation,
            "correlated-exists-set-operation",
        ),
        (shapes.not_in_subquery, "not-in-subquery"),
        (shapes.count_for_existence, "count-for-existence"),
        (shapes.literal_limit, "literal-limit"),
        (shapes.keyset_only_sweep, "keyset-only-sweep"),
        (shapes.banned_function_call, "banned-function-call"),
        (shapes.noop_upsert, NOOP_UPSERT),
        (shapes.self_assignment_update, SELF_ASSIGNMENT_UPDATE),
    ]
    .into_iter()
    .filter(|(enabled, _)| *enabled)
    .map(|(_, name)| name.to_string())
    .collect()
}

pub fn judge(
    check: &str,
    statement: &SqlStatementFileFacts,
    opts: &Evaluator<'_>,
    catalog: Option<&SchemaCatalog>,
) -> SqlBranchJudgment {
    let file = "";
    let hit = match check {
        "banned-function-call" => functions::located_findings(
            file,
            statement,
            opts.shapes,
            opts.banned_functions,
            |line| line,
        )
        .into_iter()
        .any(|(_, finding)| finding.target.as_deref() == Some(check)),
        "correlated-exists-set-operation" | "not-in-subquery" | "count-for-existence" => {
            statement.selects.iter().enumerate().any(|(index, select)| {
                select_findings::located_findings(file, select, opts.shapes, index, |line| line)
                    .into_iter()
                    .any(|(_, finding)| finding.target.as_deref() == Some(check))
            })
        }
        _ => statement_shapes::located_findings(file, statement, opts, catalog, |line| line)
            .into_iter()
            .any(|(_, finding)| finding.target.as_deref() == Some(check)),
    };
    if hit {
        SqlBranchJudgment::violation(check != "keyset-only-sweep")
    } else {
        SqlBranchJudgment::clear()
    }
}
