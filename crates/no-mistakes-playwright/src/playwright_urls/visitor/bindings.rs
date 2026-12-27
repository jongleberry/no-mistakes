use super::project_base::stable_symbol;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, Program, Statement};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Default)]
pub(super) struct Receivers {
    pub(super) direct: Vec<SymbolId>,
    namespaces: Vec<SymbolId>,
    option_receivers: Vec<SymbolId>,
    imports: no_mistakes_ts_facts::fx::FxHashMap<SymbolId, String>,
    options: Vec<SymbolId>,
    safe_keys: Vec<SymbolId>,
}

impl Receivers {
    pub(super) fn is_empty(&self) -> bool {
        self.direct.is_empty() && self.namespaces.is_empty()
    }

    /// An opaque fixture can be imported under any name. This only identifies
    /// potential suite options, never a native page or test registration.
    pub(super) fn imported_receiver(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        if let Some(member) = value.get_inner_expression().as_member_expression() {
            return stable_symbol(member.object(), scope).is_some_and(|id| {
                self.namespaces.contains(&id) && self.option_receivers.contains(&id)
            });
        }
        stable_symbol(value, scope).is_some_and(|id| self.option_receivers.contains(&id))
    }

    // Independently imported options are opaque here. Do not treat a
    // module's own paired exports (e.g. server and handler) as a suite.
    pub(super) fn separate_imports(
        &self,
        receiver: &Expression<'_>,
        value: &Expression<'_>,
        scope: &Scoping,
    ) -> bool {
        let origin =
            |expr: &Expression<'_>| stable_symbol(expr, scope).and_then(|id| self.imports.get(&id));
        matches!((origin(receiver), origin(value)), (Some(a), Some(b)) if a != b)
    }

    pub(super) fn remember(&mut self, id: SymbolId, value: &Expression<'_>, scope: &Scoping) {
        if self.safe_key(value, scope) {
            self.safe_keys.push(id);
        }
        if self.imported_receiver(value, scope) {
            self.option_receivers.push(id);
        }
        if self.has_options(value, scope) {
            self.options.push(id);
        }
    }

    fn safe_key(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        if let Expression::StringLiteral(literal) = value.get_inner_expression() {
            return literal
                .value
                .as_str()
                .is_some_and(|name| !crate::playwright_urls::overrides_project_page(name));
        }
        stable_symbol(value, scope).is_some_and(|id| self.safe_keys.contains(&id))
    }

    pub(super) fn has_options(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
        use oxc_ast::ast::ObjectPropertyKind;
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            match value.get_inner_expression() {
                Expression::ObjectExpression(object) => {
                    for item in &object.properties {
                        match item {
                            ObjectPropertyKind::ObjectProperty(property) => {
                                if static_property_key_name(&property.key)
                                    .as_deref()
                                    .map_or_else(
                                        || {
                                            !property
                                                .key
                                                .as_expression()
                                                .is_some_and(|key| self.safe_key(key, scope))
                                        },
                                        crate::playwright_urls::overrides_project_page,
                                    )
                                {
                                    return true;
                                }
                            }
                            ObjectPropertyKind::SpreadProperty(spread) => {
                                pending.push(&spread.argument);
                            }
                            _ => {}
                        }
                    }
                }
                Expression::ConditionalExpression(choice) => {
                    pending.extend([&choice.consequent, &choice.alternate]);
                }
                expr if stable_symbol(expr, scope).is_some_and(|id| self.options.contains(&id)) => {
                    return true
                }
                _ => {}
            }
        }
        false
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
                if let Some(id) = specifier.local().symbol_id.get() {
                    suite.option_receivers.push(id);
                    suite
                        .imports
                        .insert(id, crate::ast::js_literal(&import.source).into_owned());
                }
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
