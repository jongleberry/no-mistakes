//! Which calls make Node's loader: `createRequire`, only when it comes from the
//! `module` builtin.

use oxc_ast::ast::{Expression, ImportDeclaration, ImportDeclarationSpecifier};

#[derive(Default)]
pub(super) struct CreateRequire {
    /// Local names of `createRequire` and of the `module` object that holds it.
    factories: Vec<String>,
    module_objects: Vec<String>,
}

impl CreateRequire {
    pub(super) fn record_import(&mut self, import: &ImportDeclaration<'_>) {
        if !matches!(import.source.value.as_str(), Some("module" | "node:module")) {
            return;
        }
        for specifier in import.specifiers.iter().flatten() {
            let local = specifier.local().name.to_string();
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if named.imported.name() == "createRequire" {
                        self.factories.push(local);
                    }
                }
                _ => self.module_objects.push(local),
            }
        }
    }

    /// Whether `init` is `createRequire(...)`, so the variable it fills loads
    /// modules as `require` does.
    pub(super) fn is_loader(&self, init: &Expression<'_>) -> bool {
        let Expression::CallExpression(call) = init.get_inner_expression() else {
            return false;
        };
        match call.callee.get_inner_expression() {
            Expression::Identifier(callee) => self
                .factories
                .iter()
                .any(|name| *name == callee.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "createRequire"
                    && matches!(&member.object, Expression::Identifier(object)
                        if self.module_objects.iter().any(|name| *name == object.name.as_str()))
            }
            _ => false,
        }
    }
}

impl super::TsFileFacts {
    /// Loader reads are appended in import order, including rebased loads.
    #[doc(hidden)]
    pub fn is_loader_read(&self, index: usize) -> bool {
        self.namespaces
            .loader_reads
            .binary_search_by_key(&index, |&(site, _)| site)
            .is_ok()
    }

    /// Resolution uses the loader-relative key. Reports quote the original literal.
    pub(crate) fn imports_with_source(
        &self,
    ) -> impl Iterator<Item = (&super::ExtractedImport, &str)> {
        let mut originals = self.namespaces.loader_sources.iter().peekable();
        self.imports.iter().enumerate().map(move |(index, import)| {
            let source = originals
                .next_if(|(i, _)| *i == index)
                .map_or(import.specifier.as_str(), |(_, source)| source.as_str());
            (import, source)
        })
    }
}
