//! The start of a text that a method builds from known text.
use super::super::super::ScopeVisitor;
use crate::embedded::{placeholders, unpublished_sql_text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, LogicalOperator};

impl ScopeVisitor<'_> {
    /// The start of `text.trim()` and of `[first, …].filter(Boolean).join(…)`.
    pub(super) fn called_start(&self, call: &CallExpression<'_>, depth: u8) -> Option<Vec<String>> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        match member.property.name.as_str() {
            "trim" | "trimStart" | "trimEnd" => {
                let starts = self.composed_start(&member.object, depth)?;
                let one = |text: &String| !text.trim_end().trim_end_matches(';').contains(';');
                starts.iter().all(one).then_some(starts)
            }
            "join" => {
                let Expression::ArrayExpression(list) = without_filter(&member.object) else {
                    return None;
                };
                // Behind a `;` any part may start another statement.
                let separator = call.arguments.first();
                let plain = separator.is_none_or(|text| {
                    (text.as_expression().and_then(literal)).is_some_and(|text| !text.contains(';'))
                });
                let mut parts = list.elements.iter().filter_map(|part| part.as_expression());
                if !plain || parts.any(|part| self.may_end_statement(part, depth)) {
                    return None;
                }
                let first = list.elements.first()?.as_expression()?;
                let mut starts = self.composed_start(first, depth)?;
                for start in &mut starts {
                    // The next part starts the text when this one is empty.
                    if start.trim().is_empty() {
                        return None;
                    }
                    start.push(' ');
                    start.push_str(&placeholders::internal_placeholder(1));
                }
                Some(starts)
            }
            _ => None,
        }
    }

    /// Whether the known text of a joined part has a `;`.
    fn may_end_statement(&self, part: &Expression<'_>, depth: u8) -> bool {
        let part = match unwrap_ts_wrappers(part) {
            Expression::LogicalExpression(logic) if logic.operator == LogicalOperator::And => {
                &logic.right
            }
            part => part,
        };
        let starts = self.composed_start(part, depth);
        starts.is_some_and(|starts| starts.iter().any(|text| text.contains(';')))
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
