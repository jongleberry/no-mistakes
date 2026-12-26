#[derive(Clone, Copy)]
enum EffectBody<'a> {
    Function(&'a StmtFunctionDef),
    Class(&'a ruff_python_ast::StmtClassDef),
    Constructor(&'a ruff_python_ast::StmtClassDef),
    Lambda(
        &'a ruff_python_ast::ExprLambda,
        Option<&'a str>,
        Option<&'a ruff_python_ast::Arguments>,
    ),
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
                Some((Some(f.name.as_str()), &*f.parameters, None))
            }
            Self::Lambda(lambda, name, args) => {
                body.visit_expr(&lambda.body);
                lambda
                    .parameters
                    .as_deref()
                    .map(|params| (name, params, args))
            }
        };
        if let Some((name, params, args)) = params {
            let calls = parent
                .and_then(|p| p.arguments.get(name?))
                .map(Vec::as_slice)
                .unwrap_or(args.as_slice());
            for (index, param) in params.iter().enumerate() {
                let local = param.name().as_str();
                body.writes.insert(local.to_owned());
                if !body.calls.contains(local) {
                    continue;
                }
                // A default is evaluated in the defining scope. Arguments of
                // direct calls in that scope can override it independently.
                if !calls.is_empty() {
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
            Self::Lambda(l, ..) => l.start(),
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
        // A reachable child can replace a callable in an enclosing scope.
        // Retain both targets if that enclosing scope invokes the name.
        for name in &body.nonlocals {
            let mut owner = outer;
            while let Some(index) = owner {
                let enclosing = &scopes[index];
                if enclosing.body.calls.contains(name) {
                    body.calls.insert(name.clone());
                    break;
                }
                if enclosing.body.writes.contains(name) && !enclosing.body.nonlocals.contains(name)
                {
                    break;
                }
                owner = enclosing.outer;
            }
        }
        let calls = body.calls.clone();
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
