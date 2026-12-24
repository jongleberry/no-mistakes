use super::EmbeddedSqlFileFacts;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnprovenMemberQuery {
    pub span: (u32, u32),
    pub line: u32,
    pub receiver: String,
    pub reason: Option<String>,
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
        object_sql: impl FnOnce() -> Option<Vec<String>>,
    ) -> Option<Self> {
        let texts = || {
            recovered
                .sql_text
                .iter()
                .chain(recovered.variants.iter().map(|variant| &variant.sql_text))
        };
        let legacy = texts().any(|text| has_diagnostic_leading_statement(text));
        let recovered_sql = if retain_sql {
            let mut sql: Vec<_> = texts()
                .filter(|text| baseline_statement(text))
                .cloned()
                .collect();
            if !legacy {
                // None denotes a possible overwrite. Keep the site without attributing
                // the superseded text to it. A known non-SQL string is not a gap.
                if let Some(extra) = object_sql() {
                    sql.extend(extra.into_iter().filter(|text| baseline_statement(text)));
                    if sql.is_empty() {
                        return None;
                    }
                }
            }
            sql
        } else if legacy {
            Vec::new()
        } else {
            return None;
        };
        Some(Self {
            span: (call.start, call.end),
            line: recovered.line,
            reason: None,
            receiver: source[receiver.start as usize..receiver.end as usize].to_owned(),
            recovered_sql,
            ratchet_only: !legacy,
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
    text_of(object)
}

/// The `text` property that wins, unless something after it may replace it.
pub(super) fn text_of<'b, 'a>(object: &'b ObjectExpression<'a>) -> Option<&'b Expression<'a>> {
    for property in object.properties.iter().rev() {
        let property = match property {
            ObjectPropertyKind::ObjectProperty(property) => property,
            ObjectPropertyKind::MethodProperty(method) if method.key.static_name()? != "text" => {
                continue
            }
            _ => return None,
        };
        let name = property.key.static_name()?;
        if name == "text" {
            return Some(&property.value);
        }
    }
    None
}

#[doc(hidden)]
pub fn baseline_statement(sql: &str) -> bool {
    has_diagnostic_leading_statement(sql)
        || super::walk::scope::leading_keyword(sql).eq_ignore_ascii_case("values")
}

#[doc(hidden)]
pub fn uncertain_text(call: &CallExpression<'_>) -> bool {
    let Some(Expression::ObjectExpression(object)) =
        super::first_call_argument(call).map(unwrap_ts_wrappers)
    else {
        return false;
    };
    member_query_text(call).is_none() && object.properties.iter().any(|prop| matches!(prop,
        ObjectPropertyKind::ObjectProperty(p) if p.key.static_name().is_some_and(|name| name == "text")))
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
mod tests;
