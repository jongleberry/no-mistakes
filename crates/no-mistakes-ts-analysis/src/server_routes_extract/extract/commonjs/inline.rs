use super::super::ServerRouteVisitor;
use oxc_ast::ast::{Argument, Expression};

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn record_inline_require(
        &mut self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let Expression::Identifier(parent) = &member.object else {
            return;
        };
        if member.property.name != "use" {
            return;
        }
        let Some((first, rest)) = call.arguments.split_first() else {
            return;
        };
        for arg in rest {
            let Argument::CallExpression(loader) = arg else {
                continue;
            };
            if !loader.callee.is_specific_id("require") {
                continue;
            }
            let [Argument::StringLiteral(source)] = loader.arguments.as_slice() else {
                self.warn_route(call.span.start, "Cannot resolve CommonJS mount source");
                continue;
            };
            let source = no_mistakes_ts_facts::ast::js_literal(source);
            if !source.starts_with("./") && !source.starts_with("../") {
                continue;
            }
            let prefix = match first {
                Argument::FunctionExpression(_) | Argument::ArrowFunctionExpression(_) => {
                    Some(String::new())
                }
                Argument::Identifier(id) if self.const_strings.is_handler(id.name.as_str()) => {
                    Some(String::new())
                }
                _ => self.literal_arg(first),
            };
            self.facts
                .commonjs_mounts
                .push(crate::server_routes_extract::model::CommonJsMount {
                    parent: parent.name.to_string(),
                    prefix,
                    source: source.into_owned(),
                    line: crate::text::line_number(self.source, call.span.start),
                });
        }
    }
}
