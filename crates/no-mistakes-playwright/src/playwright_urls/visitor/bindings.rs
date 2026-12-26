use super::project_base::stable_symbol;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, Program, Statement};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Default)]
pub(super) struct Receivers {
    pub(super) direct: Vec<SymbolId>,
    namespaces: Vec<SymbolId>,
    option_receivers: Vec<SymbolId>,
}

impl Receivers {
    pub(super) fn is_empty(&self) -> bool {
        self.direct.is_empty() && self.namespaces.is_empty()
    }

    /// An opaque fixture can be imported under any name. This only identifies
    /// potential suite options, never a native page or test registration.
    pub(super) fn imported_receiver(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        stable_symbol(value, scope).is_some_and(|id| self.option_receivers.contains(&id))
    }

    pub(super) fn matches(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        let Some(member) = value.as_member_expression() else {
            return stable_symbol(value, scope).is_some_and(|id| self.direct.contains(&id));
        };
        member.static_property_name().and_then(|key| key.as_str()) == Some("test")
            && stable_symbol(member.object(), scope).is_some_and(|id| self.namespaces.contains(&id))
    }
}

/// Imported fixture tests can set options on the current suite. Only
/// Playwright's own test establishes the project's default page.
pub(super) fn test_bindings(program: &Program<'_>) -> (Receivers, Receivers) {
    let mut suite = Receivers::default();
    let mut native = Receivers::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let playwright =
            import.source.value == "@playwright/test" || import.source.value == "playwright/test";
        for specifier in import.specifiers.iter().flatten() {
            if !playwright {
                suite
                    .option_receivers
                    .extend(specifier.local().symbol_id.get());
            }
            let id = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if crate::ast::module_export_name(&spec.imported) == "test" =>
                {
                    spec.local.symbol_id.get()
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(spec)
                    if playwright || spec.local.name == "test" =>
                {
                    spec.local.symbol_id.get()
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                    if playwright {
                        native.namespaces.extend(spec.local.symbol_id.get());
                    }
                    suite.namespaces.extend(spec.local.symbol_id.get());
                    continue;
                }
                _ => continue,
            };
            suite.direct.extend(id);
            if playwright {
                native.direct.extend(id);
            }
        }
    }
    (suite, native)
}
