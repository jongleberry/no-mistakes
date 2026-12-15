use super::Bindings;
use crate::test_reliability::playwright_provenance::ImportRef;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Class, ClassElement, Expression, FunctionBody, MethodDefinitionKind};

impl Bindings<'_, '_> {
    pub(in crate::test_reliability::ast) fn namespace_member_origin(
        &self,
        object: &Expression<'_>,
        property: &str,
    ) -> Option<ImportRef> {
        let mut current = unwrap_ts_wrappers(object);
        for _ in 0..8 {
            let Expression::Identifier(identifier) = current else {
                break;
            };
            let symbol = self.symbol(identifier)?;
            if let Some(import) = self.import_origin(symbol, Some(property)) {
                return Some(import);
            }
            let Some(init) = self.constant_initializer(identifier) else {
                break;
            };
            current = unwrap_ts_wrappers(init);
        }
        None
    }
}

pub(super) enum ClassMember<'ast> {
    Expr(&'ast Expression<'ast>),
    Body(&'ast FunctionBody<'ast>),
}

pub(super) fn class_members<'ast, 'name>(
    class: &'ast Class<'ast>,
    property: Option<&'name str>,
) -> impl Iterator<Item = ClassMember<'ast>> + use<'ast, 'name> {
    class.body.body.iter().filter_map(move |el| match el {
        ClassElement::PropertyDefinition(f)
            if !f.r#static
                && property.is_none_or(|p| f.key.static_name().is_some_and(|n| n == p)) =>
        {
            f.value.as_ref().map(ClassMember::Expr)
        }
        ClassElement::MethodDefinition(m)
            if !m.r#static
                && m.kind == MethodDefinitionKind::Get
                && property.is_none_or(|p| m.key.static_name().is_some_and(|n| n == p)) =>
        {
            m.value.body.as_deref().map(ClassMember::Body)
        }
        _ => None,
    })
}
