// Project immutable, statically named CommonJS loads through the existing
// imported-binding path of the canonical call graph.
impl ImportCollector {
    fn global_require_available(&self) -> bool {
        !self.local_binding_shadows("require")
            && !self.predeclared_imported_bindings.contains("require")
    }

    fn is_commonjs_binding(&self, local: &str) -> bool {
        self.callee_binding_scope(local).is_some_and(|scope| {
            self.commonjs_bindings
                .get(&scope)
                .is_some_and(|names| names.contains(local))
                || (self.current_function_id().is_some()
                    && self
                        .predeclared_commonjs_bindings
                        .get(&scope)
                        .is_some_and(|names| names.contains(local)))
        })
    }

    fn record_static_commonjs_bindings(
        &mut self,
        declaration: &VariableDeclaration<'_>,
        predeclare: bool,
    ) {
        if !self.collect_value_flow
            || declaration.kind != VariableDeclarationKind::Const
            || self.current_lexical_scope_id() != 0
            || self.module_block_depth != 0
            || !self.global_require_available()
        {
            return;
        }
        for declarator in &declaration.declarations {
            let Some(init) = declarator.init.as_ref() else {
                continue;
            };
            let mut expression = init.get_inner_expression();
            let mut members = Vec::new();
            while let Expression::StaticMemberExpression(member) = expression {
                members.push(member.property.name.as_str());
                expression = member.object.get_inner_expression();
            }
            let Expression::CallExpression(call) = expression else {
                continue;
            };
            if call.optional || !is_require_callee(call.callee.get_inner_expression()) {
                continue;
            }
            let Some(specifier) = call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .and_then(static_import_specifier)
            else {
                continue;
            };
            members.reverse();
            visit_load_bindings(&declarator.id, &members, |local, imported, kind| {
                self.push_commonjs_binding(&specifier, local, imported, kind, predeclare);
            });
        }
    }

    fn record_awaited_imports(&mut self, declaration: &VariableDeclaration<'_>) {
        if !self.collect_value_flow || declaration.kind != VariableDeclarationKind::Const {
            return;
        }
        let scope = self.current_lexical_scope_id();
        for declarator in &declaration.declarations {
            // Wrappers preserve the binding, but startup classification stays conservative.
            let Some(Expression::AwaitExpression(wait)) =
                declarator.init.as_ref().map(Expression::get_inner_expression)
            else {
                continue;
            };
            let Some(specifier) = literal_import_module(wait.argument.get_inner_expression()) else {
                continue;
            };
            visit_load_bindings(&declarator.id, &[], |local, imported, kind| {
                self.value_flow.awaited_imports.push((
                    scope,
                    ImportedBinding {
                        specifier: specifier.clone(),
                        local: local.to_string(),
                        imported: imported.to_string(),
                        kind,
                        is_type_only: false,
                    },
                ));
            });
        }
    }

    fn push_commonjs_binding(
        &mut self,
        specifier: &str,
        local: &str,
        imported: &str,
        kind: ImportedBindingKind,
        predeclare: bool,
    ) {
        if predeclare {
            self.predeclared_commonjs_bindings
                .entry(self.current_lexical_scope_id())
                .or_default()
                .insert(local.to_string());
            self.value_flow
                .commonjs_imported_bindings
                .push(ImportedBinding {
                    specifier: specifier.to_string(),
                    local: local.to_string(),
                    imported: imported.to_string(),
                    kind,
                    is_type_only: false,
                });
        } else {
            self.commonjs_bindings
                .entry(self.current_lexical_scope_id())
                .or_default()
                .insert(local.to_string());
        }
    }
}

// Both loads bind either a namespace or individual named exports. Keep the
// lexical scope of an awaited import even when sibling functions reuse names.
fn visit_load_bindings(
    pattern: &BindingPattern<'_>,
    members: &[&str],
    mut visit: impl FnMut(&str, &str, ImportedBindingKind),
) {
    match pattern {
        BindingPattern::BindingIdentifier(local) => {
            if members.is_empty() {
                visit(&local.name, "*", ImportedBindingKind::Namespace);
            } else {
                visit(&local.name, &members.join("."), ImportedBindingKind::Named);
            }
        }
        BindingPattern::ObjectPattern(object) if members.is_empty() => {
            for property in &object.properties {
                let BindingPattern::BindingIdentifier(local) = &property.value else {
                    continue;
                };
                if property.key.is_computed() {
                    continue;
                }
                if let Some(imported) =
                    crate::syntax_helpers::static_property_key_name(&property.key)
                {
                    visit(&local.name, &imported, ImportedBindingKind::Named);
                }
            }
        }
        _ => {}
    }
}
