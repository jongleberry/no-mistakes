// A local parameter has no exported name. An exported helper also needs
// its argument position to find an imported callback in the caller.
type LoaderScopes = FxHashMap<usize, Option<(String, usize)>>;

impl ImportCollector {
    fn add_formal_parameters(&mut self, params: &FormalParameters<'_>) {
        for (position, param) in params.items.iter().enumerate() {
            self.add_binding_names(&param.pattern);
            if param
                .pattern
                .get_binding_identifier()
                .is_some_and(|id| id.name == "require")
            {
                let scope = self.current_lexical_scope_id();
                let exported = self.current_function().filter(|name| {
                    self.exported_functions.contains(name) && param.initializer.is_none()
                });
                if let Some(scopes) = &mut self.created_requires.parameter_scopes {
                    scopes.insert(scope, exported.map(|name| (name, position)));
                }
            }
        }
        if let Some(rest) = &params.rest {
            self.add_binding_names(&rest.rest.argument);
        }
        self.record_value_parameters(params);
    }

    // A test can inject a loader through a parameter, even via a replaced global.
    // A runner can invoke the callback without a statically visible call site.
    fn record_injected_require(&mut self, call: &CallExpression<'_>) {
        let Some(scopes) = &self.created_requires.parameter_scopes else {
            return;
        };
        if !is_require_callee(call.callee.get_inner_expression()) {
            for (position, arg) in call.arguments.iter().enumerate() {
                let Some(name) = arg.as_expression().and_then(simple_callee_name) else {
                    continue;
                };
                let head = name.split('.').next().unwrap_or_default();
                if (self.imported_bindings.contains(head)
                    || self.predeclared_imported_bindings.contains(head))
                    && !self.callee_shadows_import(head)
                {
                    self.namespace
                        .facts
                        .imported_arguments
                        .push((call.span.start, position, name));
                }
            }
            return;
        }
        let Some(owner) = self
            .callee_binding_scope("require")
            .and_then(|id| scopes.get(&id))
        else {
            return;
        };
        let Some(path) = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(static_import_specifier)
        else {
            return;
        };
        if let Some((owner, position)) = owner {
            // The path belongs to the callback, which can live in another directory.
            self.namespace
                .facts
                .injected_paths
                .push((owner.clone(), *position, path));
            return;
        }
        let index = self.imports.len();
        self.push(&path, ImportKind::Require, call.span.start as usize);
        if let Some(import) = self.imports.get_mut(index) {
            import.runtime_reachable = true;
        }
    }
}

impl ImportCollector {
    fn record_loader_forwards(&mut self, program: &Program<'_>) {
        if self.created_requires.parameter_scopes.is_none() || !self.global_require_available() {
            return;
        }
        let mut aliases = FxHashMap::default();
        let mut attached = true;
        for statement in &program.body {
            match statement {
                Statement::VariableDeclaration(decl)
                    if decl.kind == VariableDeclarationKind::Const =>
                {
                    for d in &decl.declarations {
                        if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                            (&d.id, &d.init)
                        {
                            if let Some(load) = forwarded_require(init, &aliases) {
                                aliases.insert(id.name.to_string(), load);
                            }
                        }
                    }
                }
                Statement::ExpressionStatement(stmt) => {
                    let Expression::AssignmentExpression(a) =
                        stmt.expression.get_inner_expression()
                    else {
                        continue;
                    };
                    if a.operator != oxc_syntax::operator::AssignmentOperator::Assign {
                        continue;
                    }
                    let Some(member) = a.left.as_member_expression() else {
                        continue;
                    };
                    let Some(head) = simple_callee_name(member.object()) else {
                        continue;
                    };
                    let Some(key) = member.static_property_name().and_then(|key| key.as_str())
                    else {
                        continue;
                    };
                    let root = head.split('.').next().unwrap_or_default();
                    if self.local_binding_shadows(root)
                        || self.predeclared_imported_bindings.contains(root)
                    {
                        continue;
                    }
                    let writes = &mut self.namespace.facts.forwarded_loaders;
                    let export = match head.as_str() {
                        "module" if key == "exports" => {
                            // The exports shorthand still points to the original object.
                            attached = false;
                            writes.clear();
                            None
                        }
                        "exports" if !attached => continue,
                        "exports" | "module.exports" => Some(key.to_owned()),
                        _ => continue,
                    };
                    writes.push((export, forwarded_require(&a.right, &aliases)));
                }
                _ => {}
            }
        }
    }
}

fn forwarded_require(
    expr: &Expression<'_>,
    aliases: &FxHashMap<String, (String, Option<String>)>,
) -> Option<(String, Option<String>)> {
    let expr = expr.get_inner_expression();
    let (base, key) = if let Some(member) = expr.as_member_expression() {
        (
            member.object().get_inner_expression(),
            Some(member.static_property_name()?.as_str()?.to_owned()),
        )
    } else {
        (expr, None)
    };
    match base {
        Expression::Identifier(id) => {
            let (source, imported) = aliases.get(id.name.as_str())?;
            Some((source.clone(), key.or_else(|| imported.clone())))
        }
        Expression::CallExpression(call)
            if is_require_callee(call.callee.get_inner_expression()) =>
        {
            Some((
                static_import_specifier(call.arguments.first()?.as_expression()?)?,
                key,
            ))
        }
        _ => None,
    }
}
