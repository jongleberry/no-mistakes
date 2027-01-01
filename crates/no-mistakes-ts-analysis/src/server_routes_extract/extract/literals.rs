use super::ServerRouteVisitor;
use crate::server_routes_extract::model::Framework;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind,
};

impl ServerRouteVisitor<'_> {
    pub(super) fn route_args(&self, args: &[Argument<'_>], allow_named: bool) -> Vec<String> {
        if args.is_empty() {
            return Vec::new();
        }
        if allow_named && args.len() >= 2 {
            let first = self.literal_arg(&args[0]);
            let second = self.literal_args(&args[1]);
            if first.is_some_and(|value| !value.starts_with('/')) {
                let named_paths = second
                    .into_iter()
                    .filter(|value| value.starts_with('/'))
                    .collect::<Vec<_>>();
                if !named_paths.is_empty() {
                    return named_paths;
                }
            }
        }
        let first = &args[0];
        self.literal_args(first)
            .into_iter()
            .filter(|path| path.starts_with('/') || !allow_named)
            .collect()
    }

    pub(super) fn literal_arg(&self, arg: &Argument<'_>) -> Option<String> {
        match arg {
            Argument::StringLiteral(value) => {
                Some(no_mistakes_ts_facts::ast::js_literal(value).into_owned())
            }
            Argument::TemplateLiteral(template) if template.expressions.is_empty() => Some(
                template
                    .quasis
                    .iter()
                    .filter_map(|quasi| {
                        quasi
                            .value
                            .cooked
                            .map(|_| no_mistakes_ts_facts::ast::template_quasi_text(quasi))
                    })
                    .collect::<Vec<_>>()
                    .join(""),
            ),
            Argument::Identifier(id) => self.const_strings.get(id.name.as_str()),
            _ => None,
        }
    }

    pub(super) fn literal_args(&self, arg: &Argument<'_>) -> Vec<String> {
        match arg {
            Argument::ArrayExpression(array) => array
                .elements
                .iter()
                .filter_map(|element| self.literal_element(element))
                .collect(),
            _ => self.literal_arg(arg).into_iter().collect(),
        }
    }

    pub(super) fn literal_element(&self, element: &ArrayExpressionElement<'_>) -> Option<String> {
        match element {
            ArrayExpressionElement::StringLiteral(value) => {
                Some(no_mistakes_ts_facts::ast::js_literal(value).into_owned())
            }
            ArrayExpressionElement::TemplateLiteral(template)
                if template.expressions.is_empty() =>
            {
                Some(
                    template
                        .quasis
                        .iter()
                        .filter_map(|quasi| {
                            quasi
                                .value
                                .cooked
                                .map(|_| no_mistakes_ts_facts::ast::template_quasi_text(quasi))
                        })
                        .collect::<Vec<_>>()
                        .join(""),
                )
            }
            ArrayExpressionElement::Identifier(id) => self.const_strings.get(id.name.as_str()),
            _ => None,
        }
    }
}

pub(super) fn is_lookup_or_delete_call(framework: Framework, args: &[Argument<'_>]) -> bool {
    if args.len() == 1 {
        return true;
    }
    framework == Framework::Heuristic && args.len() >= 2 && args[1..].iter().all(is_non_handler_arg)
}

fn is_non_handler_arg(arg: &Argument<'_>) -> bool {
    let Some(expr) = arg.as_expression().map(unwrap_ts_wrappers) else {
        return false;
    };
    match expr {
        Expression::ObjectExpression(obj) => is_lookup_options_object(obj),
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::TemplateLiteral(_) => true,
        _ => false,
    }
}

fn is_lookup_options_object(obj: &ObjectExpression<'_>) -> bool {
    obj.properties.iter().all(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(p) => {
            !p.key.is_computed()
                && static_property_key_name(&p.key).is_some_and(|key| key != "handler")
        }
        ObjectPropertyKind::MethodProperty(m) => {
            !m.key.is_computed()
                && static_property_key_name(&m.key).is_some_and(|key| key != "handler")
        }
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}
