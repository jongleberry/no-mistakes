use super::EmbeddedSqlFileFacts;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind, PropertyKind};
use oxc_span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnprovenMemberQuery {
    pub span: (u32, u32),
    pub line: u32,
    pub receiver: String,
    pub recovered_sql: Vec<String>,
    pub ratchet_only: bool,
}

impl UnprovenMemberQuery {
    pub(super) fn from_call(
        call: Span,
        receiver: Span,
        source: &str,
        recovered: &super::EmbeddedSqlCall,
        retain_sql: bool,
        object_sql: impl FnOnce() -> Vec<String>,
    ) -> Option<Self> {
        let mut sql = recovered
            .sql_text
            .iter()
            .chain(recovered.variants.iter().map(|variant| &variant.sql_text))
            .filter(|sql| has_diagnostic_leading_statement(sql));
        let (recovered_sql, ratchet_only) = match sql.next() {
            Some(first) if retain_sql => {
                (std::iter::once(first).chain(sql).cloned().collect(), false)
            }
            Some(_) => (Vec::new(), false),
            None if retain_sql => {
                let mut sql = object_sql();
                sql.retain(|text| has_diagnostic_leading_statement(text));
                if sql.is_empty() {
                    return None;
                }
                (sql, true)
            }
            None => return None,
        };
        Some(Self {
            span: (call.start, call.end),
            line: recovered.line,
            receiver: source[receiver.start as usize..receiver.end as usize].to_owned(),
            recovered_sql,
            ratchet_only,
        })
    }
}

#[doc(hidden)]
pub fn member_query_text<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    super::member_query_receiver(call)?;
    let Expression::ObjectExpression(object) =
        unwrap_ts_wrappers(super::first_call_argument(call)?)
    else {
        return None;
    };
    let mut text = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.key.is_computed() {
            return None;
        }
        if property
            .key
            .static_name()
            .is_some_and(|name| name == "text")
        {
            if property.kind != PropertyKind::Init || property.method || text.is_some() {
                return None;
            }
            text = Some(&property.value);
        }
    }
    text
}

#[doc(hidden)]
pub fn query_text_alternatives<'a>(
    expression: &'a Expression<'a>,
    mut visit: impl FnMut(&'a Expression<'a>),
) {
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        if let Expression::ConditionalExpression(choice) = unwrap_ts_wrappers(expression) {
            pending.push(&choice.alternate);
            pending.push(&choice.consequent);
        } else {
            visit(expression);
        }
    }
}

#[doc(hidden)]
pub fn has_diagnostic_leading_statement(sql: &str) -> bool {
    super::walk::scope::has_diagnostic_leading_statement(sql)
}

/// Keep a span unless every rule that shares this profile suppresses its line.
///
/// An empty rule list is a direct extract, not a vacuous suppression.
pub fn keep_unproven_span(source: &str, span: (u32, u32), rule_ids: &[String]) -> bool {
    if rule_ids.is_empty() {
        return true;
    }
    let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(source, span.0 as usize);
    !rule_ids
        .iter()
        .all(|rule_id| crate::hooks::has_matching_disable_directive(source, line, rule_id))
}

pub fn retain_unproven_spans(facts: &mut EmbeddedSqlFileFacts, source: &str) {
    if let Some(sites) = &mut facts.ratchet_unproven {
        sites.extend(facts.unproven_member_queries.iter().cloned());
    }
    let rule_ids = facts.postgres_rule_ids.clone();
    facts
        .unproven_member_queries
        .retain(|site| !site.ratchet_only && keep_unproven_span(source, site.span, &rule_ids));
}

#[cfg(test)]
mod tests {
    use super::member_query_text;
    use oxc_ast::ast::{Expression, Statement};
    use std::path::Path;

    #[test]
    fn member_query_text_rejects_missing_spread_computed_and_duplicate_properties() {
        let cases = [
            ("client.query();", false),
            ("client.query({ ...opts, text: 'SELECT 1' });", false),
            ("client.query({ [key]: 'SELECT 1' });", false),
            ("client.query({ text() {}, other: 1 });", false),
            (
                "client.query({ text: 'SELECT 1', text: 'SELECT 2', other: 1 });",
                false,
            ),
            ("client.query({ other: 1, text: 'SELECT 1' });", true),
        ];
        for (source, expected) in cases {
            no_mistakes_ts_facts::ast::with_program(Path::new("query.ts"), source, |program, _| {
                let Some(Statement::ExpressionStatement(stmt)) = program.body.first() else {
                    panic!("expected expression statement");
                };
                let Expression::CallExpression(call) = &stmt.expression else {
                    panic!("expected call expression");
                };
                assert_eq!(member_query_text(call).is_some(), expected, "{source}");
            })
            .unwrap();
        }
    }
}
