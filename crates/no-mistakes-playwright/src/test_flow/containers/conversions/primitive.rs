use super::{Expression, ObjectPropertyKind, References};
use oxc_ast::ast::{FunctionBody, ObjectMethodKind, Statement};

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn string_hint(&mut self, value: &Expression<'ast>) {
        self.converted(value, super::Conversion::StringHint);
    }

    pub(super) fn primitive_hooks(
        &mut self,
        value: &Expression<'ast>,
        properties: &[ObjectPropertyKind<'ast>],
        string_hint: bool,
    ) {
        let hooks = if string_hint {
            ["toString", "valueOf"]
        } else {
            ["valueOf", "toString"]
        };
        for hook in hooks {
            self.literal_member(value, Some(hook), true);
            if primitive_result(properties, hook) {
                break;
            }
        }
    }
}

// Only skip the fallback when the selected method has an established
// primitive result. A later spread or dynamic key may replace it.
fn primitive_result(properties: &[ObjectPropertyKind<'_>], hook: &str) -> bool {
    let mut default_string = hook == "toString";
    for item in properties.iter().rev() {
        match item {
            ObjectPropertyKind::MethodProperty(method) => {
                let Some(name) = method.key.static_name() else {
                    return false;
                };
                if name == hook {
                    return method.kind == ObjectMethodKind::Method
                        && !method.value.r#async
                        && !method.value.generator
                        && literal_return(method.value.body.as_deref());
                }
            }
            ObjectPropertyKind::ObjectProperty(field) => {
                if super::prototype(field) {
                    default_string = false;
                }
                let Some(name) = field.key.static_name() else {
                    return false;
                };
                if name == hook {
                    return match field.value.get_inner_expression() {
                        Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => {
                            arrow.body.as_expression().is_some_and(primitive)
                        }
                        Expression::FunctionExpression(func)
                            if !func.r#async && !func.generator =>
                        {
                            literal_return(func.body.as_deref())
                        }
                        _ => false,
                    };
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => return false,
        }
    }
    default_string
}

fn literal_return(body: Option<&FunctionBody<'_>>) -> bool {
    matches!(body.map(|body| body.statements.as_slice()), Some([Statement::ReturnStatement(stmt)])
        if stmt.argument.as_ref().is_none_or(primitive))
}

fn primitive(value: &Expression<'_>) -> bool {
    let value = value.get_inner_expression();
    (value.is_literal() && !matches!(value, Expression::RegExpLiteral(_)))
        || value.is_no_substitution_template()
}
