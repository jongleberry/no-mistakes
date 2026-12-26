//! Object literals and cooked template text in helper arguments.

use super::{held, ScopeVisitor};
use crate::embedded::helpers::SiteArg;
use oxc_ast::ast::{ObjectPropertyKind, PropertyKey};

pub(super) fn cooked_template(template: &oxc_ast::ast::TemplateLiteral<'_>) -> Option<String> {
    template.quasis.first()?.value.cooked.as_ref()?;
    Some(no_mistakes_ts_facts::ast::template_quasi_text(template.quasis.first()?).into_owned())
}

pub(super) fn object_literal(
    visitor: &ScopeVisitor<'_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
) -> Option<SiteArg> {
    let mut props = Vec::with_capacity(object.properties.len());
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.key.is_computed() {
            return None;
        }
        let key = match &property.key {
            PropertyKey::StaticIdentifier(ident) => ident.name.to_string(),
            PropertyKey::StaticStringLiteral(literal) => {
                no_mistakes_ts_facts::ast::js_literal(literal).into_owned()
            }
            _ => return None,
        };
        props.push((key, held(visitor, &property.value)?));
    }
    Some(SiteArg::Object(props))
}
