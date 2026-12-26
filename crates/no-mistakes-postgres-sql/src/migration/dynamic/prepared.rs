use super::{
    expression, routine, tokenize, unread::Executes, DynamicSql, RoutineBody, TokenWithSpan,
};
use std::collections::BTreeSet;

/// The policy reader borrows peeled DO statements before migration replay
/// consumes them. Keep the three output orders separate, as before.
pub(in crate::migration) struct Routines<'a> {
    pub(in crate::migration) sql: &'a str,
    pub(in crate::migration) peeled: Vec<DynamicSql>,
    pub(in crate::migration) schema: Vec<DynamicSql>,
    pub(in crate::migration) executions: (Vec<DynamicSql>, BTreeSet<usize>),
}

impl<'a> Routines<'a> {
    pub(in crate::migration) fn new(sql: &'a str) -> Self {
        let mut peeled = Vec::new();
        let mut schema = Vec::new();
        let executions = project(sql, |body, tokens| {
            // Dollar-quoted DO bodies already supplied direct AST metadata.
            let output = if body.direct_facts_already_recovered {
                &mut peeled
            } else {
                &mut schema
            };
            output.extend(routine::schema_statements(body, tokens));
        });
        Self {
            sql,
            peeled,
            schema,
            executions,
        }
    }
}

/// Share only identical escape-aware tokenizations. The policy reader's
/// raw Unicode pass has different literal semantics and stays independent.
pub(super) fn project(
    sql: &str,
    mut schema: impl FnMut(&RoutineBody, &[TokenWithSpan]),
) -> (Vec<DynamicSql>, BTreeSet<usize>) {
    let mut result = Vec::new();
    let mut unread = BTreeSet::new();
    for body in routine::bodies(sql) {
        let tokens = tokenize(&body.sql);
        schema(&body, &tokens);
        let mut texts = Executes::default();
        result.extend(expression::extract_body(&body, &tokens, &mut texts));
        if body.executed && texts.any_unread() {
            unread.extend(body.source_order.first());
        }
    }
    (result, unread)
}
