#[derive(Clone, Copy)]
enum EffectBody<'a> {
    Function(&'a StmtFunctionDef),
    Class(&'a ruff_python_ast::StmtClassDef),
    Constructor(&'a ruff_python_ast::StmtClassDef),
    Lambda(&'a ruff_python_ast::ExprLambda),
}

impl<'a> EffectBody<'a> {
    fn collect(self, body: &mut BodyEffects<'a>, parent: Option<&BodyEffects<'a>>) {
        let params = match self {
            Self::Class(class) | Self::Constructor(class) => {
                body.class = true;
                body.visit_body(&class.body);
                if matches!(self, Self::Constructor(_)) {
                    for name in ["__new__", "__init__"] {
                        if body.writes.contains(name) {
                            body.calls.insert(name.to_owned());
                        }
                    }
                }
                return;
            }
            Self::Function(f) => {
                if !runs_body(f) {
                    return;
                }
                body.visit_body(&f.body);
                Some((Some(f.name.as_str()), &*f.parameters))
            }
            Self::Lambda(lambda) => {
                body.visit_expr(&lambda.body);
                lambda.parameters.as_deref().map(|params| (None, params))
            }
        };
        if let Some((name, params)) = params {
            let calls = parent.and_then(|p| p.arguments.get(name?));
            for (index, param) in params.iter().enumerate() {
                let local = param.name().as_str();
                body.writes.insert(local.to_owned());
                if !body.calls.contains(local) {
                    continue;
                }
                // A default is evaluated in the defining scope. Arguments of
                // direct calls in that scope can override it independently.
                if let Some(calls) = calls {
                    for args in calls {
                        if let Some(value) =
                            args.find_argument_value(local, index).or(param.default())
                        {
                            body.callback(value);
                        }
                    }
                } else if let Some(value) = param.default() {
                    body.callback(value);
                }
            }
        }
    }

    fn position(self) -> ruff_text_size::TextSize {
        match self {
            Self::Function(f) => f.start(),
            Self::Class(c) | Self::Constructor(c) => c.start(),
            Self::Lambda(l) => l.start(),
        }
    }
}

struct EffectScope<'a> {
    body: BodyEffects<'a>,
    outer: Option<usize>,
}

// Class namespaces participate in eager lookup, but are never closure
// parents of their methods, nested classes, or lambdas.
fn closure_parent(scopes: &[EffectScope<'_>], index: usize) -> Option<usize> {
    if scopes[index].body.class {
        scopes[index].outer
    } else {
        Some(index)
    }
}

fn summarize_calls(root: &StmtFunctionDef, postponed: bool) -> CallEffects {
    let mut summary = CallEffects::default();
    let mut pending = vec![(EffectBody::Function(root), None)];
    let mut seen = BTreeSet::new();
    let mut scopes: Vec<EffectScope> = Vec::new();
    while let Some((target, outer)) = pending.pop() {
        if !seen.insert((
            target.position(),
            matches!(target, EffectBody::Constructor(_)),
        )) {
            continue;
        }
        let mut body = BodyEffects {
            postponed,
            ..BodyEffects::default()
        };
        target.collect(&mut body, outer.map(|index: usize| &scopes[index].body));
        summary
            .writes
            .extend(body.globals.intersection(&body.writes).cloned());
        let current = scopes.len();
        let outer_calls = std::mem::take(&mut body.outer_calls);
        let calls = std::mem::take(&mut body.calls);
        let eager = std::mem::take(&mut body.eager);
        scopes.push(EffectScope { body, outer });
        let parent = closure_parent(&scopes, current);
        pending.extend(eager.into_iter().map(|target| (target, parent)));
        resolve_helpers(&scopes, current, calls, &mut pending, &mut summary);
        if let Some(index) = outer {
            resolve_helpers(&scopes, index, outer_calls, &mut pending, &mut summary);
        } else {
            summary.calls.extend(outer_calls);
        }
    }
    summary
}

// Follow local aliases and lexical definitions iteratively. Only names with
// no local binding need resolution against the live module namespace.
fn resolve_helpers<'a>(
    scopes: &[EffectScope<'a>],
    current: usize,
    calls: BTreeSet<String>,
    pending: &mut Vec<(EffectBody<'a>, Option<usize>)>,
    summary: &mut CallEffects,
) {
    let mut names: Vec<_> = calls.into_iter().map(|name| (current, name)).collect();
    let mut seen = BTreeSet::new();
    while let Some((index, name)) = names.pop() {
        if !seen.insert((index, name.clone())) {
            continue;
        }
        let scope = &scopes[index];
        let body = &scope.body;
        if let Some(targets) = body.nested.get(&name) {
            let parent = closure_parent(scopes, index);
            pending.extend(targets.iter().map(|&target| (target, parent)));
        }
        if let Some(aliases) = body.aliases.get(&name) {
            names.extend(aliases.iter().map(|alias| (index, alias.clone())));
        }
        // A global declaration bypasses enclosing helpers, but an assignment
        // in this very body can also provide the callable.
        if body.globals.contains(&name) {
            summary.calls.insert(name);
        } else if !body.writes.contains(&name) {
            if let Some(outer) = scope.outer {
                names.push((outer, name));
            } else {
                summary.calls.insert(name);
            }
        }
    }
}

impl Reader<'_> {
    // Follow the same module functions as direct_call, without spending
    // more call budget or growing the native stack on recursive helpers.
    fn invalidate_globals(&mut self, mut pending: Vec<usize>) -> bool {
        let mut seen = BTreeSet::new();
        let mut changed = false;
        while let Some(position) = pending.pop() {
            if !self.has_globals || !seen.insert(position) {
                continue;
            }
            let function = self.definitions[&position];
            let effects = self
                .effects
                .entry(position)
                .or_insert_with(|| summarize_calls(function, self.postponed));
            for call in &effects.calls {
                pending.extend(self.file.functions.get(call));
                pending.extend(self.possible.get(call).into_iter().flatten());
            }
            let scope = self.scopes.last_mut().expect("call scope");
            for name in &effects.writes {
                scope.global_writes.insert(name.clone(), None);
                scope.global_imports.remove(name);
                scope.uncertain_globals.insert(name.clone());
                changed = true;
            }
        }
        changed
    }
}
