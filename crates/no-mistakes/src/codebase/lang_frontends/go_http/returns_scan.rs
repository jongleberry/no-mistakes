fn infer_return_prefix(
    key: &(Option<String>, String),
    decls: &DeclMap<'_>,
    source: &str,
    depth: usize,
    active: &mut HashSet<(Option<String>, String)>,
) -> Option<String> {
    if depth >= 4 || !active.insert(key.clone()) {
        return None;
    }
    let &(_, body, func) = decls.get(key)?;
    let mut env = seed_params(func, source);
    let named_result = first_named_result(func, source);
    let mut locals = HashSet::new();
    let mut returns = Vec::new();
    scan_returns(
        body,
        decls,
        source,
        &mut env,
        &mut locals,
        named_result.as_deref(),
        depth,
        active,
        &mut returns,
    );
    active.remove(key);
    let first = returns.first()?.clone()?;
    returns
        .iter()
        .all(|r| r.as_ref() == Some(&first))
        .then_some(first)
}

fn eval_return_expr(
    expr: Node<'_>,
    decls: &DeclMap<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
    depth: usize,
    active: &mut HashSet<(Option<String>, String)>,
) -> RouterState {
    let state = eval_receiver(expr, source, env);
    if !matches!(state, RouterState::NotRouter) {
        return state;
    }
    let Some(name) = unwrap_parens(expr)
        .filter(|n| n.kind() == "call_expression")
        .and_then(|c| c.child_by_field_name("function"))
        .filter(|n| n.kind() == "identifier")
        .and_then(|f| source.get(f.byte_range()))
    else {
        return RouterState::NotRouter;
    };
    let key = (None, name.to_owned());
    if !matches!(decls.get(&key), Some(&(true, _, _))) {
        return RouterState::NotRouter;
    }
    infer_return_prefix(&key, decls, source, depth + 1, active)
        .map_or_else(|| RouterState::Tainted(String::new()), RouterState::Prefix)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Tracks local bindings and return prefixes within a single Go body"
)]
fn scan_returns(
    node: Node<'_>,
    decls: &DeclMap<'_>,
    source: &str,
    env: &mut HashMap<String, RouterState>,
    locals: &mut HashSet<String>,
    named_result: Option<&str>,
    depth: usize,
    active: &mut HashSet<(Option<String>, String)>,
    returns: &mut Vec<Option<String>>,
) {
    match node.kind() {
        "func_literal" | "function_declaration" | "method_declaration" => {}
        "short_var_declaration" | "assignment_statement" => {
            if let (Some(left), Some(right)) = (
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) {
                let (mut lc, mut rc) = (left.walk(), right.walk());
                let pairs: Vec<_> = left
                    .named_children(&mut lc)
                    .filter(|n| n.kind() != "comment")
                    .zip(
                        right
                            .named_children(&mut rc)
                            .filter(|n| n.kind() != "comment"),
                    )
                    .filter(|(l, _)| l.kind() == "identifier")
                    .map(|(l, r)| {
                        let id = source[l.byte_range()].to_owned();
                        let st = eval_return_expr(r, decls, source, env, depth, active);
                        (id, st)
                    })
                    .collect();
                for (id, st) in pairs {
                    if node.kind() == "short_var_declaration" {
                        locals.insert(id.clone());
                    }
                    env.insert(id, st);
                }
            }
        }
        "var_spec" => {
            if let Some(values) = node.child_by_field_name("value") {
                let mut cursor = node.walk();
                let names: Vec<_> = node
                    .children_by_field_name("name", &mut cursor)
                    .filter_map(|n| source.get(n.byte_range()))
                    .collect();
                let states: Vec<_> = (0u32..)
                    .take(names.len())
                    .map(|i| {
                        values.named_child(i).map_or(RouterState::NotRouter, |r| {
                            eval_return_expr(r, decls, source, env, depth, active)
                        })
                    })
                    .collect();
                for (name, st) in names.into_iter().zip(states) {
                    locals.insert(name.to_owned());
                    env.insert(name.to_owned(), st);
                }
            }
        }
        "return_statement" => {
            let mut cursor = node.walk();
            let list = node
                .named_children(&mut cursor)
                .find(|n| n.kind() == "expression_list");
            let prefix = match list.and_then(first_expression) {
                Some(expr) => match eval_return_expr(expr, decls, source, env, depth, active) {
                    RouterState::Prefix(p) => Some(p),
                    _ => None,
                },
                None => named_result.and_then(|name| match env.get(name) {
                    Some(RouterState::Prefix(p)) => Some(p.clone()),
                    _ => None,
                }),
            };
            returns.push(prefix);
        }
        "block"
        | "if_statement"
        | "for_statement"
        | "expression_switch_statement"
        | "type_switch_statement" => {
            let conditional = node.kind() != "block";
            let mut branch_env = env.clone();
            let mut branch_locals = HashSet::new();
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                scan_returns(
                    child,
                    decls,
                    source,
                    &mut branch_env,
                    &mut branch_locals,
                    named_result,
                    depth,
                    active,
                    returns,
                );
            }
            for (k, v) in branch_env {
                if !branch_locals.contains(&k) && env.get(&k) != Some(&v) {
                    let next = if conditional {
                        RouterState::Tainted(String::new())
                    } else {
                        v
                    };
                    env.insert(k, next);
                }
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                scan_returns(
                    child,
                    decls,
                    source,
                    env,
                    locals,
                    named_result,
                    depth,
                    active,
                    returns,
                );
            }
        }
    }
}
