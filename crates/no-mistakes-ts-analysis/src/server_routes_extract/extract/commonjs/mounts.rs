use super::{Argument, Expression};
use crate::server_routes_extract::model::{CommonJsMount, Framework};
use oxc_ast::ast::{ArrayExpression, CallExpression};

// Express flattens handler arrays. Preserve holes and spreads as unknown
// entries for the diagnostics pass, without recursing on source depth.
pub(in crate::server_routes_extract::extract) fn mount_elements<'a>(
    array: &'a ArrayExpression<'a>,
) -> impl Iterator<Item = Option<&'a Expression<'a>>> {
    let mut pending = vec![array.elements.iter()];
    std::iter::from_fn(move || loop {
        let Some(item) = pending.last_mut()?.next() else {
            pending.pop();
            continue;
        };
        let value = item.as_expression().map(Expression::get_inner_expression);
        if let Some(Expression::ArrayExpression(nested)) = value {
            pending.push(nested.elements.iter());
        } else {
            return Some(value);
        }
    })
}

impl super::super::ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn required_source(
        &self,
        expr: &Expression<'_>,
    ) -> Option<String> {
        match expr.get_inner_expression() {
            Expression::CallExpression(loader) if loader.callee.is_specific_id("require") => {
                let [Argument::StringLiteral(source)] = loader.arguments.as_slice() else {
                    return None;
                };
                Some(no_mistakes_ts_facts::ast::js_literal(source).into_owned())
            }
            Expression::Identifier(id) => self
                .const_strings
                .module_source(id.name.as_str())
                .map(str::to_owned),
            _ => None,
        }
    }

    pub(in crate::server_routes_extract::extract) fn record_inline_require(
        &mut self,
        call: &CallExpression<'_>,
    ) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let Expression::Identifier(parent) = &member.object else {
            return;
        };
        let Some((first, rest)) = call.arguments.split_first() else {
            return;
        };
        let express = self
            .facts
            .bindings
            .get(parent.name.as_str())
            .is_some_and(|b| b.framework == Framework::Express);
        let required = first
            .as_expression()
            .and_then(|expr| self.required_source(expr));
        let pathless = match first {
            Argument::FunctionExpression(_) | Argument::ArrowFunctionExpression(_) => true,
            Argument::ArrayExpression(array) => !array
                .elements
                .iter()
                .any(|item| self.literal_element(item).is_some()),
            Argument::Identifier(id) => self.const_strings.is_handler(id.name.as_str()),
            _ => false,
        };
        let line = crate::text::line_number(self.source, call.span.start);
        for (index, arg) in call.arguments.iter().enumerate() {
            // Preserve direct inline mounts on factory-created receivers. The
            // first, named and array forms require a known Express receiver.
            if !express && (index == 0 || !matches!(arg, Argument::CallExpression(_))) {
                continue;
            }
            let mut record = |expr: &Expression<'_>| {
                let Some(source) = self.required_source(expr) else {
                    if matches!(expr, Expression::CallExpression(loader) if loader.callee.is_specific_id("require"))
                    {
                        self.facts.dynamic_mount_lines.push(line);
                    }
                    return;
                };
                if !source.starts_with("./") && !source.starts_with("../") {
                    return;
                }
                let prefix = if index == 0 || pathless {
                    Some(String::new())
                } else {
                    self.literal_arg(first)
                };
                self.facts.commonjs_mounts.push(CommonJsMount {
                    parent: parent.name.to_string(),
                    candidate_prefix: index == 0 && required.is_some() && !rest.is_empty(),
                    required_prefix: if index > 0 { required.clone() } else { None },
                    source,
                    prefix,
                    line,
                });
            };
            if let Argument::ArrayExpression(array) = arg {
                for expr in mount_elements(array).flatten() {
                    record(expr);
                }
            } else if let Some(expr) = arg.as_expression() {
                record(expr);
            }
        }
    }
}
