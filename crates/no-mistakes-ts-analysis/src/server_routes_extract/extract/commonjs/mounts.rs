use super::{Argument, Expression};

impl super::super::ServerRouteVisitor<'_> {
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
        let Some(first) = call.arguments.first() else {
            return;
        };
        let mut pathless = match first {
            Argument::FunctionExpression(_) | Argument::ArrowFunctionExpression(_) => true,
            Argument::Identifier(id) => self.const_strings.is_handler(id.name.as_str()),
            _ => false,
        };
        for (index, arg) in call.arguments.iter().enumerate() {
            let source = match arg {
                Argument::CallExpression(loader) if loader.callee.is_specific_id("require") => {
                    pathless |= index == 0;
                    let [Argument::StringLiteral(source)] = loader.arguments.as_slice() else {
                        self.facts
                            .dynamic_mount_lines
                            .push(crate::text::line_number(self.source, call.span.start));
                        continue;
                    };
                    no_mistakes_ts_facts::ast::js_literal(source).into_owned()
                }
                Argument::Identifier(id) => {
                    let Some(source) = self.const_strings.module_source(id.name.as_str()) else {
                        continue;
                    };
                    pathless |= index == 0;
                    source.to_owned()
                }
                _ => continue,
            };
            if !source.starts_with("./") && !source.starts_with("../") {
                continue;
            }
            let prefix = if pathless {
                Some(String::new())
            } else {
                self.literal_arg(first)
            };
            self.facts
                .commonjs_mounts
                .push(crate::server_routes_extract::model::CommonJsMount {
                    parent: parent.name.to_string(),
                    prefix,
                    source,
                    line: crate::text::line_number(self.source, call.span.start),
                });
        }
    }
}
