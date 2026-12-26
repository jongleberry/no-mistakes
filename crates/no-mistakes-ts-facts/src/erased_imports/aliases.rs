use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Statement, TSImportEqualsDeclaration, TSModuleReference};
use std::collections::BTreeMap;

/// A local alias reads its namespace at runtime only when the alias survives emit.
#[derive(Default)]
pub(super) struct Aliases<'a> {
    children: FxHashMap<&'a str, Vec<&'a str>>,
    declarations: FxHashSet<u32>,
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
        self.declarations.insert(import.span.start);
        self.children
            .entry(root.name.as_str())
            .or_default()
            .push(import.id.name.as_str());
    }

    pub(super) fn contains(&self, statement: &Statement<'_>) -> bool {
        matches!(statement, Statement::TSImportEqualsDeclaration(import)
            if self.declarations.contains(&import.span.start))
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
