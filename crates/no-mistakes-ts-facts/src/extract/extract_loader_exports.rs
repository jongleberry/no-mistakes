// Node starts with exports and module.exports pointing at the same object.
// Keep writes on the object so detaching and restoring either name preserves
// its members. Indices also keep long assignment chains iterative.
#[derive(Default)]
struct LoaderObject {
    origin: Option<(String, Option<String>)>,
    members: Vec<(String, usize)>,
}

#[derive(Default)]
struct LoaderExports {
    module: usize,
    exports: usize,
    aliases: FxHashMap<String, usize>,
    objects: Vec<LoaderObject>,
}

impl ImportCollector {
    fn record_loader_forwards(&mut self, program: &Program<'_>) {
        if self.created_requires.parameter_scopes.is_none()
            || !self.global_require_available()
            || self.local_binding_shadows("module")
            || self.predeclared_imported_bindings.contains("module")
        {
            return;
        }
        let mut state = LoaderExports::default();
        state.objects.push(LoaderObject::default());
        if self.local_binding_shadows("exports")
            || self.predeclared_imported_bindings.contains("exports")
        {
            state.exports = state.allocate(None);
        }
        for statement in &program.body {
            match statement {
                Statement::VariableDeclaration(decl)
                    if decl.kind == VariableDeclarationKind::Const =>
                {
                    for d in &decl.declarations {
                        let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init)
                        else {
                            continue;
                        };
                        let value = state.assign(init);
                        state.aliases.insert(id.name.to_string(), value);
                    }
                }
                Statement::ExpressionStatement(stmt)
                    if matches!(
                        stmt.expression.get_inner_expression(),
                        Expression::AssignmentExpression(_)
                    ) =>
                {
                    state.assign(&stmt.expression);
                }
                _ => {}
            }
        }
        let object = &state.objects[state.module];
        let writes = &mut self.namespace.facts.forwarded_loaders;
        if object.origin.is_some() {
            writes.push((None, object.origin.clone()));
        }
        for (member, value) in &object.members {
            writes.push((Some(member.clone()), state.objects[*value].origin.clone()));
        }
    }
}

enum LoaderTarget {
    Module,
    Exports,
    Member(usize, String),
}

impl LoaderExports {
    fn target(&self, target: &AssignmentTarget<'_>) -> Option<LoaderTarget> {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            return (id.name == "exports").then_some(LoaderTarget::Exports);
        }
        let member = target.as_member_expression()?;
        let key = member.static_property_name()?.as_str()?;
        let base = member.object().get_inner_expression();
        if key == "exports" && matches!(base, Expression::Identifier(id) if id.name == "module") {
            return Some(LoaderTarget::Module);
        }
        Some(LoaderTarget::Member(self.object(base)?, key.to_owned()))
    }

    fn allocate(&mut self, origin: Option<(String, Option<String>)>) -> usize {
        let index = self.objects.len();
        self.objects.push(LoaderObject {
            origin,
            members: Vec::new(),
        });
        index
    }

    fn object(&self, expr: &Expression<'_>) -> Option<usize> {
        let name = simple_callee_name(expr)?;
        match name.as_str() {
            "module.exports" => Some(self.module),
            "exports" => Some(self.exports),
            _ => self.aliases.get(&name).copied(),
        }
    }

    fn assign(&mut self, expr: &Expression<'_>) -> usize {
        let mut expr = expr.get_inner_expression();
        let mut targets = Vec::new();
        while let Expression::AssignmentExpression(a) = expr {
            if a.operator != oxc_syntax::operator::AssignmentOperator::Assign {
                break;
            }
            // Capture the receiver before a nested assignment can rebind it.
            if let Some(target) = self.target(&a.left) {
                targets.push(target);
            }
            expr = a.right.get_inner_expression();
        }
        let value = self.value(expr);
        for target in targets.into_iter().rev() {
            match target {
                LoaderTarget::Exports => self.exports = value,
                LoaderTarget::Module => self.module = value,
                LoaderTarget::Member(index, key) => self.objects[index].members.push((key, value)),
            }
        }
        value
    }

    fn value(&mut self, expr: &Expression<'_>) -> usize {
        if let Some(index) = self.object(expr) {
            return index;
        }
        let mut origin = loader_require_source(expr).map(|source| (source, None));
        if let Some(member) = expr.as_member_expression() {
            if let Some(key) = member.static_property_name().and_then(|key| key.as_str()) {
                let base = member.object().get_inner_expression();
                if let Some(index) = self.object(base) {
                    let object = &self.objects[index];
                    if let Some((_, value)) =
                        object.members.iter().rev().find(|(name, _)| name == key)
                    {
                        return *value;
                    }
                    origin = object
                        .origin
                        .as_ref()
                        // A nested read belongs to the selected group. Only
                        // a whole module can supply a new top-level name.
                        .map(|(source, group)| {
                            (
                                source.clone(),
                                Some(group.clone().unwrap_or_else(|| key.to_owned())),
                            )
                        });
                } else {
                    origin =
                        loader_require_source(base).map(|source| (source, Some(key.to_owned())));
                }
            }
        }
        self.allocate(origin)
    }
}

fn loader_require_source(expr: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    if !is_require_callee(call.callee.get_inner_expression()) {
        return None;
    }
    static_import_specifier(call.arguments.first()?.as_expression()?)
}
