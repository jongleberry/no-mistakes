//! The start of a text that a method builds from known text.
use super::super::super::ScopeVisitor;
use super::{unread, MAX_JOINED};
use crate::embedded::{placeholders, unpublished_sql_text, QueryStart};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, LogicalOperator};

impl ScopeVisitor<'_> {
    /// The start of `text.trim()` and of `[first, …].filter(Boolean).join(…)`.
    pub(super) fn called_start(
        &self,
        call: &CallExpression<'_>,
        depth: u8,
        position: Option<u32>,
    ) -> Option<Vec<QueryStart>> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        match member.property.name.as_str() {
            "trim" | "trimStart" | "trimEnd" => {
                let starts = self.composed_start(&member.object, depth, position)?;
                let one = |start: &QueryStart| {
                    !(start.sql.trim_end().trim_end_matches(';')).contains(';')
                };
                starts.iter().all(one).then_some(starts)
            }
            "join" => {
                let Expression::ArrayExpression(list) = without_filter(&member.object) else {
                    return None;
                };
                let separator = match call.arguments.first() {
                    Some(text) => text.as_expression().and_then(literal)?,
                    None => ",".to_string(),
                };
                let (first, rest) = list.elements.split_first()?;
                let mut starts = self.composed_start(first.as_expression()?, depth, position)?;
                let mut after = String::new();
                for part in rest {
                    after.push_str(&separator);
                    after.push_str(&self.joined_part(part.as_expression(), depth, position));
                    if after.len() > MAX_JOINED {
                        return Some(vec![unread()]);
                    }
                }
                if starts.iter().any(|start| start.sql.len() > MAX_JOINED) {
                    return Some(vec![unread()]);
                }
                // Behind a `;` any part may start another statement, and the next
                // part starts the text when the first is empty.
                let apart =
                    |start: &QueryStart| start.sql.contains(';') || start.sql.trim().is_empty();
                if after.contains(';') || starts.iter().any(apart) {
                    return None;
                }
                for start in &mut starts {
                    start.sql.push_str(&after);
                    start.open = true;
                }
                Some(starts)
            }
            _ => None,
        }
    }

    /// The text of a joined part, or a marker when it is not read. A part that can
    /// be left out counts as there.
    fn joined_part(
        &self,
        part: Option<&Expression<'_>>,
        depth: u8,
        position: Option<u32>,
    ) -> String {
        let part = part.map(|part| match unwrap_ts_wrappers(part) {
            Expression::LogicalExpression(logic) if logic.operator == LogicalOperator::And => {
                &logic.right
            }
            _ => part,
        });
        let texts = part.and_then(|part| self.composed_start(part, depth, position));
        match texts.as_deref() {
            Some([one]) => one.sql.clone(),
            // Any of them may end the statement.
            Some(texts) if texts.iter().any(|text| text.sql.contains(';')) => ";".to_string(),
            _ => placeholders::internal_placeholder(1),
        }
    }
}

/// The text of a literal without a value in it.
fn literal(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(expr) {
        text @ Expression::StringLiteral(_) => unpublished_sql_text(text),
        text @ Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            unpublished_sql_text(text)
        }
        _ => None,
    }
}

/// `list` in `list.filter(Boolean)`, which leaves out only empty parts.
fn without_filter<'a, 'b>(expr: &'b Expression<'a>) -> &'b Expression<'a> {
    let expr = unwrap_ts_wrappers(expr);
    if let Expression::CallExpression(call) = expr {
        if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
            let boolean = |argument: &Expression<'_>| matches!(argument, Expression::Identifier(id) if id.name == "Boolean");
            let only = call.arguments.first().filter(|_| call.arguments.len() == 1);
            if member.property.name == "filter"
                && (only.and_then(|argument| argument.as_expression())).is_some_and(boolean)
            {
                return unwrap_ts_wrappers(&member.object);
            }
        }
    }
    expr
}
