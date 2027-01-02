//! Source evidence for advice only. A name is never proof of a value.
use super::EmbeddedSqlCall;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

impl EmbeddedSqlCall {
    pub(crate) fn note_input(&mut self, expr: &Expression<'_>, source: &str) {
        if self.unresolved_input.is_none() {
            self.unresolved_input = Self::input_name(expr, source);
        }
    }

    pub(crate) fn input_name(expr: &Expression<'_>, source: &str) -> Option<Box<str>> {
        let mut expr = unwrap_ts_wrappers(expr);
        // A fluent receiver can contain the entire statement. Identify a
        // single non-literal input without guessing among multiple links.
        let mut argument = None;
        while let Expression::CallExpression(call) = expr {
            let Expression::StaticMemberExpression(member) = &call.callee else {
                break;
            };
            if member.property.name != "append" {
                break;
            }
            let arg = call.arguments.first()?.as_expression()?;
            if !matches!(
                arg,
                Expression::StringLiteral(_) | Expression::TaggedTemplateExpression(_)
            ) && argument.replace(arg).is_some()
            {
                return None;
            }
            expr = &member.object;
        }
        let input = match argument.unwrap_or(expr) {
            Expression::CallExpression(call) => &call.callee,
            value @ (Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ChainExpression(_)) => value,
            Expression::ConditionalExpression(choice) => &choice.test,
            _ => return None,
        };
        let text = input.span().source_text(source);
        if text.len() <= 100 && !text.contains(['\n', '\r', '`']) {
            Some(text.into())
        } else if let Expression::StaticMemberExpression(member) = input {
            Some(member.property.name.as_str().into())
        } else {
            None
        }
    }

    /// Appended to the original reason, without changing the verdict or its codes.
    pub fn input_advice(&self) -> String {
        if self.lock_helper_origin && !self.callee.is_empty() {
            return format!("; cannot follow the executor through `{}`. Pass it directly to a helper with a visible SQL literal", self.callee);
        }
        self.unresolved_input.as_deref().map_or_else(String::new, |input| {
            format!("; cannot determine SQL from `{input}`. Replace it with a literal SQL fragment or branch between complete statements and bind data separately")
        })
    }
}
