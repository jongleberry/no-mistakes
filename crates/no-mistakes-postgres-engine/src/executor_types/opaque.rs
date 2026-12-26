use super::{parts, FxHashMap, TSType, TSTypeName};
use oxc_ast::ast::{Declaration, Statement, TSTypeAliasDeclaration};

/// Only follow aliases to reject a proof. No alias introduces executor identity.
#[derive(Default)]
pub(crate) struct OpaqueAliases(FxHashMap<String, bool>);

impl OpaqueAliases {
    /// Type aliases are visible before their declaration. Inspect only direct
    /// declarations of this statement list, restoring shadowed names on exit.
    pub(crate) fn enter(&mut self, statements: &[Statement<'_>]) -> Option<Self> {
        let mut aliases = FxHashMap::default();
        for statement in statements {
            let declaration = match statement {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                _ => statement.as_declaration(),
            };
            if let Some(Declaration::TSTypeAliasDeclaration(alias)) = declaration {
                aliases.insert(alias.id.name.as_str(), alias.as_ref());
            }
        }
        if aliases.is_empty() {
            return None;
        }
        let previous = Self(self.0.clone());
        for name in aliases.keys() {
            self.0.remove(*name);
        }
        // Memoize each alias once, including forward references. A cycle
        // cannot establish a contract.
        for name in aliases.keys() {
            self.resolve(name, &aliases, 0);
        }
        Some(previous)
    }

    fn resolve(
        &mut self,
        name: &str,
        aliases: &FxHashMap<&str, &TSTypeAliasDeclaration<'_>>,
        depth: usize,
    ) -> bool {
        if let Some(value) = self.0.get(name) {
            return *value;
        }
        let Some(alias) = aliases.get(name) else {
            return false;
        };
        self.0.insert(name.to_string(), true);
        let result = alias.type_parameters.is_some()
            || depth >= 64
            || opaque(&alias.type_annotation, &mut |id| {
                self.resolve(id, aliases, depth + 1)
            });
        self.0.insert(name.to_string(), result);
        result
    }

    pub(crate) fn parameters(
        &mut self,
        params: Option<&oxc_ast::ast::TSTypeParameterDeclaration<'_>>,
    ) -> Option<Self> {
        let params = params?;
        let previous = Self(self.0.clone());
        for param in &params.params {
            self.0.insert(param.name.name.to_string(), true);
        }
        Some(previous)
    }

    pub(crate) fn restore(&mut self, previous: Option<Self>) {
        if let Some(previous) = previous {
            *self = previous;
        }
    }

    pub(crate) fn member(&self, ty: &TSType<'_>) -> bool {
        opaque(ty, &mut |name| self.0.get(name) == Some(&true))
    }

    pub(crate) fn intersection(&self, ty: &TSType<'_>) -> bool {
        match ty {
            TSType::TSIntersectionType(_) => self.member(ty),
            TSType::TSUnionType(union) => union.types.iter().any(|item| self.intersection(item)),
            _ => parts(ty).is_some_and(|items| items.iter().any(|item| self.intersection(item))),
        }
    }
}

fn opaque(ty: &TSType<'_>, alias: &mut impl FnMut(&str) -> bool) -> bool {
    if let Some(items) = parts(ty) {
        return items.iter().any(|item| opaque(item, alias));
    }
    match ty {
        TSType::TSAnyKeyword(_)
        | TSType::TSUnknownKeyword(_)
        | TSType::TSNeverKeyword(_)
        | TSType::TSConditionalType(_)
        | TSType::TSIndexedAccessType(_)
        | TSType::TSImportType(_) => true,
        TSType::TSUnionType(union) => union.types.iter().any(|item| opaque(item, alias)),
        TSType::TSTypeReference(reference) => matches!(&reference.type_name,
            TSTypeName::IdentifierReference(id) if alias(id.name.as_str())),
        _ => false,
    }
}
