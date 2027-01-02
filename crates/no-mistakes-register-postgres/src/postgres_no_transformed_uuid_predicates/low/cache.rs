use crate::postgres::sql_identifier_syntax::helper_recovery::ApplicationKey;
use crate::postgres::sql_identifier_syntax::literal_projection::{
    project_literals, LiteralProjection,
};
use crate::postgres::sql_identifier_syntax::TransformedLiteral;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) type Span = (Option<ApplicationKey>, (u32, u32));
pub(super) fn literals<'a>(
    file: &'a CheckFileFacts,
    facts: &CheckFactMap,
    path: &Path,
    source: &str,
) -> &'a BTreeMap<Span, TransformedLiteral> {
    file.postgres_for_policy()
        .sql_identifier_syntax
        .transformed_literals
        .get_or_init(|| {
            project_literals(
                file,
                facts,
                path,
                source,
                LiteralProjection {
                    project: |statement| statement.transformed_column_uses.clone(),
                    parse: |text| {
                        let statement =
                            crate::postgres::statements::extract_sql_statement_facts_with_bounds(
                                text, false,
                            );
                        if statement.parse_failed {
                            Err(())
                        } else {
                            Ok(statement.transformed_column_uses)
                        }
                    },
                    rebase: |fact, base| fact.line += base - 1,
                    position: |fact| (fact.line, fact.column_position),
                    parse_metric: "postgres.no_transformed_uuid_predicates.low.literal_parses",
                },
            )
        })
}

pub(super) fn recovered_finding(
    root: &Path,
    caller: &Path,
    sql: &crate::postgres::RecoveredSql,
    use_: &crate::postgres::statements::SqlTransformedColumnUseFact,
    table: &str,
) -> no_mistakes_rule_kernel::finding::RuleFinding {
    let (origin, line) =
        crate::postgres::sql_identifier_syntax::helper_recovery::Recovered::position(
            sql,
            use_.line,
            use_.column_position,
            caller,
        );
    let origin_rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, origin);
    let mut relocated = use_.clone();
    relocated.line = line;
    super::super::scan::finding(&origin_rel, table, &relocated)
}

pub(super) fn recovered_site(
    root: &Path,
    caller: &Path,
    sql: &crate::postgres::RecoveredSql,
    use_: &crate::postgres::statements::SqlTransformedColumnUseFact,
    execution: u32,
) -> super::super::groups::Site {
    let at = use_.expression_site;
    let (origin, _) = crate::postgres::sql_identifier_syntax::helper_recovery::Recovered::position(
        sql, at.0, at.1, caller,
    );
    let mut position = (1, 1);
    let offset = sql
        .sql
        .char_indices()
        .find_map(|(index, character)| {
            let found = (position == at).then_some(index);
            position = if character == '\n' {
                (position.0 + 1, 1)
            } else {
                (position.0, position.1 + 1)
            };
            found
        })
        .and_then(|index| sql.origins.get(index))
        .map(|offset| *offset as usize);
    (
        no_mistakes_core::codebase::ts_source::relative_slash_path(root, origin),
        offset,
        at,
        Some((
            no_mistakes_core::codebase::ts_source::relative_slash_path(root, caller),
            false,
            execution as usize,
        )),
        sql.invocations.at(&sql.sql, at),
    )
}
