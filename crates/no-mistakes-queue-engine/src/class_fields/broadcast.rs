//! A declared Broadcast type establishes a possible publisher, never its stream.
use crate::extract_helpers::export_name;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, TSType, TSTypeName};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub(super) struct BroadcastTypes {
    imports: FxHashMap<String, (Option<SymbolId>, String, String)>,
}

impl BroadcastTypes {
    pub(super) fn import(&mut self, specifier: &ImportDeclarationSpecifier<'_>, source: &str) {
        let imported = match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(spec) => export_name(&spec.imported),
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => "*".to_owned(),
            ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => "default".to_owned(),
        };
        let id = specifier.local();
        self.imports.insert(
            id.name.to_string(),
            (id.symbol_id.get(), source.to_owned(), imported),
        );
    }

    fn binding(
        &self,
        id: &oxc_ast::ast::IdentifierReference<'_>,
        scope: Option<&Scoping>,
    ) -> Option<(&str, &str)> {
        let (symbol, source, imported) = self.imports.get(id.name.as_str())?;
        if scope
            .zip(id.reference_id.get())
            .is_some_and(|(scope, reference)| scope.get_reference(reference).symbol_id() != *symbol)
        {
            return None;
        }
        Some((source, imported))
    }

    pub(super) fn record(
        &self,
        ty: &TSType<'_>,
        scope: Option<&Scoping>,
        at: u32,
        out: &mut super::FieldQueues<'_>,
    ) {
        let reference = match ty {
            TSType::TSParenthesizedType(inner) => {
                return self.record(&inner.type_annotation, scope, at, out)
            }
            TSType::TSUnionType(union) => {
                for member in &union.types {
                    self.record(member, scope, at, out);
                }
                return;
            }
            TSType::TSTypeReference(reference) => reference,
            _ => return,
        };
        let (id, member) = match &reference.type_name {
            TSTypeName::IdentifierReference(id) => (id, None),
            TSTypeName::QualifiedName(name) => {
                let TSTypeName::IdentifierReference(ns) = &name.left else {
                    return;
                };
                (ns, Some(name.right.name.as_str()))
            }
            _ => return,
        };
        let Some((source, imported)) = self.binding(id, scope) else {
            return;
        };
        let name = member.map_or_else(
            || imported.to_owned(),
            |member| no_mistakes_ts_facts::ast::namespace_path::through(imported, member),
        );
        if source == "glide-mq" {
            if name == "Broadcast" {
                out.broadcast_types.insert(at);
            }
        } else {
            out.imported_types
                .entry(at)
                .or_default()
                .push((source.to_owned(), name));
        }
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
                if self.binding(id, scope) == Some(("glide-mq", "*")))
    }
}
