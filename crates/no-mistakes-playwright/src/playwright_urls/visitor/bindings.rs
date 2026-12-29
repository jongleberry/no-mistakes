use super::project_base::stable_symbol;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier, Program, Statement};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Default)]
pub(super) struct Receivers {
    pub(super) direct: Vec<SymbolId>,
    mergers: Vec<SymbolId>,
    factory_results: Vec<SymbolId>,
    namespaces: Vec<SymbolId>,
    option_receivers: Vec<SymbolId>,
    pub(super) uses: Vec<SuiteUse>,
    pub(super) computed: super::computed::Computed,
    options: Vec<SymbolId>,
    plain: Vec<SymbolId>,
}

impl Receivers {
    pub(super) fn candidate(&self, id: SymbolId) -> bool {
        self.direct.contains(&id)
            || self.option_receivers.contains(&id)
            || self.factory_results.contains(&id)
    }

    /// An opaque fixture may supply options without registering native tests.
    pub(super) fn imported_receiver(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        if let Some(member) = value.get_inner_expression().as_member_expression() {
            return stable_symbol(member.object(), scope).is_some_and(|id| {
                self.namespaces.contains(&id) && self.option_receivers.contains(&id)
            });
        }
        stable_symbol(value, scope).is_some_and(|id| self.option_receivers.contains(&id))
    }

    pub(super) fn remember(&mut self, id: SymbolId, value: &Expression<'_>, scope: &Scoping) {
        self.computed.remember(id, value, scope);
        if let Expression::CallExpression(call) = value {
            if stable_symbol(&call.callee, scope).is_some_and(|id| self.mergers.contains(&id)) {
                self.direct.push(id);
                self.option_receivers.push(id);
            } else if stable_symbol(&call.callee, scope)
                .is_some_and(|id| scope.symbol_flags(id).is_import())
            {
                // Only a registration with a bound page is evidence here.
                // Imported middleware factories can also return a .use receiver.
                self.factory_results.push(id);
            }
        }
        // Local extensions of named fixtures retain the imported suite receiver.
        if super::project_base::extension_base(value, |_| true)
            .is_some_and(|base| self.imported_receiver(base, scope))
        {
            self.option_receivers.push(id);
        }
        if self.has_options(value, scope) {
            self.options.push(id);
            if self.plain_options(value, scope) {
                self.plain.push(id);
            }
        }
    }

    pub(super) fn has_options(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        self.options_inner(value, scope, true)
    }

    fn plain_options(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        match value.get_inner_expression() {
            Expression::ObjectExpression(obj) => obj
                .properties
                .iter()
                .all(|prop| matches!(prop, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(_))),
            expr => stable_symbol(expr, scope).is_some_and(|id| self.plain.contains(&id)),
        }
    }

    pub(super) fn has_static_options(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        self.options_inner(value, scope, false)
    }

    fn options_inner(&self, value: &Expression<'_>, scope: &Scoping, computed: bool) -> bool {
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
                                            computed
                                                && !property.key.as_expression().is_some_and(
                                                    |key| self.computed.safe_key(key, scope),
                                                )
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
                Expression::LogicalExpression(choice) => {
                    // A local fallback cannot make an imported left operand static.
                    let and = choice.operator == oxc_ast::ast::LogicalOperator::And;
                    pending.push(if and { &choice.right } else { &choice.left });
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
                suite
                    .option_receivers
                    .extend(specifier.local().symbol_id.get());
            }
            let id = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if playwright && spec.imported.name() == "mergeTests" =>
                {
                    suite.mergers.extend(spec.local.symbol_id.get());
                    continue;
                }
                ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if playwright
                        && crate::ast::module_export_name(&spec.imported) == "devices" =>
                {
                    suite.computed.devices.extend(spec.local.symbol_id.get());
                    continue;
                }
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

mod usage;
pub use usage::SuiteUse;
