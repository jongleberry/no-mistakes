use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Class, ClassElement, Expression};

pub(super) fn eager_evaluation_may_throw(class: &Class<'_>) -> bool {
    !class.decorators.is_empty()
        || class.heritage.is_some()
        || class.body.body.iter().any(|element| match element {
            ClassElement::StaticBlock(_) => true,
            ClassElement::MethodDefinition(method) => {
                method.key.is_computed() || !method.decorators.is_empty()
            }
            ClassElement::PropertyDefinition(property) => {
                property.key.is_computed()
                    || !property.decorators.is_empty()
                    || (property.r#static
                        && property.value.as_ref().is_some_and(initializer_may_throw))
            }
            ClassElement::AccessorProperty(property) => {
                property.key.is_computed()
                    || !property.decorators.is_empty()
                    || (property.r#static
                        && property.value.as_ref().is_some_and(initializer_may_throw))
            }
            ClassElement::TSIndexSignature(_) => false,
        })
}

fn initializer_may_throw(expr: &Expression<'_>) -> bool {
    !unwrap_ts_wrappers(expr).is_literal()
}
