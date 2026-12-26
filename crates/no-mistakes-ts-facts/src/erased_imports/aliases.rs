use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Statement, TSImportEqualsDeclaration, TSModuleReference};
use std::collections::BTreeMap;

/// A local alias reads its namespace at runtime only when the alias survives emit.
#[derive(Default)]
pub(super) struct Aliases<'a> {
    children: FxHashMap<&'a str, Vec<&'a str>>,
    declarations: FxHashSet<u32>,
    locals: FxHashSet<&'a str>,
    exported: FxHashSet<&'a str>,
}

impl<'a> Aliases<'a> {
    pub(super) fn record(&mut self, import: &'a TSImportEqualsDeclaration<'a>) {
        let root = match &import.module_reference {
            TSModuleReference::QualifiedName(name) => {
                let Some((root, _)) = crate::extract::import_equals_root(name) else {
                    return;
                };
                root
            }
            TSModuleReference::IdentifierReference(name) => name,
            TSModuleReference::ExternalModuleReference(_) => return,
        };
        self.locals.insert(import.id.name.as_str());
        self.declarations.insert(import.span.start);
        self.children
            .entry(root.name.as_str())
            .or_default()
            .push(import.id.name.as_str());
    }

    /// A separate export clause has the same emit ambiguity as export import.
    pub(super) fn export_local(&mut self, specifier: &oxc_ast::ast::ExportSpecifier<'_>) -> bool {
        let name = crate::ast::module_export_name(&specifier.local);
        self.export_name(name.as_ref())
    }

    fn export_name(&mut self, name: &str) -> bool {
        let Some(local) = self.locals.get(name) else {
            return false;
        };
        self.exported.insert(*local);
        true
    }

    pub(super) fn exported_modules(
        &self,
        imported: &BTreeMap<String, Vec<&str>>,
    ) -> FxHashSet<String> {
        imported
            .iter()
            .filter(|(_, names)| names.iter().any(|name| self.exported.contains(name)))
            .map(|(module, _)| module.clone())
            .collect()
    }

    pub(super) fn nested(&mut self, statement: &'a Statement<'a>) {
        use oxc_ast::ast::{Declaration, TSNamespaceDeclarationBody};
        if let Statement::ExportDeclaration(export) = statement {
            if let Declaration::TSImportEqualsDeclaration(import) = &export.declaration {
                self.record(import);
                self.exported.insert(import.id.name.as_str());
                return;
            }
        }
        let Some((namespace, _)) = crate::extract::top_level_namespace(statement) else {
            return;
        };
        let mut body = &namespace.body;
        while let TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) = body {
            body = &inner.body;
        }
        if let TSNamespaceDeclarationBody::TSModuleBlock(block) = body {
            for statement in &block.body {
                match statement {
                    Statement::TSImportEqualsDeclaration(import) => self.record(import),
                    _ => self.nested(statement),
                }
            }
        }
    }

    pub(super) fn skip_alias(&mut self, statement: &Statement<'_>) -> bool {
        use oxc_ast::ast::{ExportDefaultDeclarationKind, Expression};
        let import = match statement {
            Statement::ExportDefaultDeclaration(export) => {
                return matches!(&export.declaration, ExportDefaultDeclarationKind::Identifier(id)
                    if self.export_name(id.name.as_str()));
            }
            Statement::TSExportAssignment(export) => {
                return matches!(&export.expression, Expression::Identifier(id)
                    if self.export_name(id.name.as_str()));
            }
            Statement::TSImportEqualsDeclaration(import) => import,
            Statement::ExportDeclaration(export) => {
                let oxc_ast::ast::Declaration::TSImportEqualsDeclaration(import) =
                    &export.declaration
                else {
                    return false;
                };
                import
            }
            _ => return false,
        };
        self.declarations.contains(&import.span.start)
    }

    pub(super) fn expand(&self, imported: &mut BTreeMap<String, Vec<&'a str>>) {
        if self.children.is_empty() {
            return;
        }
        for names in imported.values_mut() {
            let mut seen = FxHashSet::default();
            let mut index = 0;
            while index < names.len() {
                let name = names[index];
                if seen.insert(name) {
                    if let Some(children) = self.children.get(name) {
                        names.extend(children);
                    }
                }
                index += 1;
            }
        }
    }
}
