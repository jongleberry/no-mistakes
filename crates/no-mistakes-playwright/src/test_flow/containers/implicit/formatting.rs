use super::super::conversions::Conversion;
use super::{resolve, Argument, CallExpression, ContainerFacts, Expression, References, Syntax};
use oxc_ast_visit::Visit;

pub(in crate::test_flow) fn formatted<'ast>(
    syntax: &Syntax<'_, 'ast>,
    call: &CallExpression<'ast>,
) -> Option<ContainerFacts> {
    let mut visitor = References {
        syntax,
        operation_depth: 0,
        await_depth: 0,
        execution: Default::default(),
        facts: ContainerFacts::default(),
    };
    visitor.format_args(call, true).then_some(visitor.facts)
}

impl<'ast> References<'_, '_, 'ast> {
    // console.dir disables custom inspection unless its options override it.
    fn dir_inspection(&self, call: &CallExpression<'ast>) -> bool {
        let Some(options) = call.arguments.get(1).and_then(Argument::as_expression) else {
            return false;
        };
        let Expression::ObjectExpression(object) = resolve(self.syntax, options) else {
            return true;
        };
        object.properties.iter().any(|item| match item {
            super::ObjectPropertyKind::ObjectProperty(field) if field.key.is_specific_static_name("customInspect") =>
                !matches!(field.value.get_inner_expression(), Expression::BooleanLiteral(flag) if !flag.value),
            super::ObjectPropertyKind::SpreadProperty(_) => true,
            _ => false,
        })
    }

    // Node consumes one argument per recognized placeholder. %% is literal.
    pub(in crate::test_flow::containers) fn format_args(
        &mut self,
        call: &CallExpression<'ast>,
        walk: bool,
    ) -> bool {
        let method = crate::test_flow::syntax::console_method(call, self.syntax.semantic);
        if method == Some("dir") && !self.dir_inspection(call) {
            return false;
        }
        if method == Some("assert")
            && call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .is_some_and(|arg| truthy(resolve(self.syntax, arg)))
        {
            return false;
        }
        let label = matches!(
            method,
            Some(
                "time"
                    | "timeLog"
                    | "timeEnd"
                    | "count"
                    | "countReset"
                    | "profile"
                    | "profileEnd"
                    | "timeStamp"
            )
        );
        let mut args = call.arguments.iter();
        if label || method == Some("assert") {
            let Some(first) = args.next().and_then(Argument::as_expression) else {
                return false;
            };
            if label {
                self.converted(first, Conversion::StringHint);
                if walk {
                    self.visit_expression(first);
                }
            }
        }
        let Some(first) = args.next().and_then(Argument::as_expression) else {
            return label;
        };
        let format = match resolve(self.syntax, first) {
            Expression::StringLiteral(text) => text.value.as_str(),
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
                .quasis
                .first()
                .and_then(|q| q.value.cooked)
                .and_then(|s| s.as_str()),
            _ => None,
        };
        let mut found = label;
        if let Some(format) = format {
            let mut chars = format.chars();
            while chars.any(|c| c == '%') {
                let Some(code) = chars.next() else { break };
                if !"jsifdoOc".contains(code) {
                    continue;
                }
                let Some(expr) = args.next().and_then(Argument::as_expression) else {
                    break;
                };
                found |= self.placeholder(expr, code, walk);
            }
        } else {
            found |= self.inspect_argument(first);
        }
        for expr in args.filter_map(Argument::as_expression) {
            found |= self.inspect_argument(expr);
        }
        found
    }

    fn inspect_argument(&mut self, expr: &Expression<'ast>) -> bool {
        if !self.custom_inspection(expr) {
            return false;
        }
        self.facts.operations.invokes_inline = true;
        self.facts.references.invokes_inline = true;
        true
    }

    fn placeholder(&mut self, expr: &Expression<'ast>, code: char, walk: bool) -> bool {
        let kind = match code {
            'j' => Conversion::Json,
            'd' => Conversion::Primitive,
            'o' | 'O' => return self.inspect_argument(expr),
            'c' => return false,
            's' if self.inspect_argument(expr) => return true,
            _ => Conversion::StringHint,
        };
        self.converted(expr, kind);
        if walk {
            self.visit_expression(expr);
        }
        true
    }
}

fn truthy(value: &Expression<'_>) -> bool {
    match value {
        Expression::BooleanLiteral(flag) => flag.value,
        Expression::NumericLiteral(number) => number.value != 0.0,
        Expression::StringLiteral(text) => !text.value.is_empty(),
        Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::ClassExpression(_) => true,
        _ => false,
    }
}
