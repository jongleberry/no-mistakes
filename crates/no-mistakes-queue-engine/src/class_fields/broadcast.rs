//! A declared Broadcast type establishes a possible publisher, never its stream.
use crate::extract_helpers::export_name;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, TSType, TSTypeName};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub(super) struct BroadcastTypes {
    named: FxHashMap<String, Option<SymbolId>>,
    namespaces: FxHashMap<String, Option<SymbolId>>,
}

impl BroadcastTypes {
    pub(super) fn import(&mut self, specifier: &ImportDeclarationSpecifier<'_>) {
        let names = match specifier {
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => &mut self.namespaces,
            ImportDeclarationSpecifier::ImportSpecifier(spec)
                if export_name(&spec.imported) == "Broadcast" =>
            {
                &mut self.named
            }
            _ => return,
        };
        let local = specifier.local();
        names.insert(local.name.to_string(), local.symbol_id.get());
    }

    pub(super) fn namespace_constructor(
        &self,
        callee: &Expression<'_>,
        scope: Option<&Scoping>,
    ) -> bool {
        let Expression::StaticMemberExpression(member) = callee.get_inner_expression() else {
            return false;
        };
        member.property.name == "Broadcast"
            && matches!(member.object.get_inner_expression(), Expression::Identifier(id)
                if Self::matches_name(&self.namespaces, id, scope))
    }

    pub(super) fn matches(&self, ty: &TSType<'_>, scope: Option<&Scoping>) -> bool {
        if let TSType::TSParenthesizedType(inner) = ty {
            return self.matches(&inner.type_annotation, scope);
        }
        if let TSType::TSUnionType(union) = ty {
            return union.types.iter().any(|member| self.matches(member, scope));
        }
        let TSType::TSTypeReference(reference) = ty else {
            return false;
        };
        let (id, names) = match &reference.type_name {
            TSTypeName::IdentifierReference(id) => (id, &self.named),
            TSTypeName::QualifiedName(name) if name.right.name == "Broadcast" => {
                let TSTypeName::IdentifierReference(ns) = &name.left else {
                    return false;
                };
                (ns, &self.namespaces)
            }
            _ => return false,
        };
        Self::matches_name(names, id, scope)
    }

    fn matches_name(
        names: &FxHashMap<String, Option<SymbolId>>,
        id: &oxc_ast::ast::IdentifierReference<'_>,
        scope: Option<&Scoping>,
    ) -> bool {
        let Some(symbol) = names.get(id.name.as_str()) else {
            return false;
        };
        scope
            .zip(id.reference_id.get())
            .is_none_or(|(scope, reference)| scope.get_reference(reference).symbol_id() == *symbol)
    }
}
