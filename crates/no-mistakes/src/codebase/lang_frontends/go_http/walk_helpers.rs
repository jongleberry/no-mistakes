#[derive(Default)]
pub(super) struct WalkSink {
    pub(super) active: HashSet<(Option<String>, String)>,
    pub(super) mounted: HashSet<(Option<String>, String)>,
    pub(super) owners: Vec<(Option<String>, Option<usize>)>,
    pub(super) owner_aliases: Vec<super::mounted::OwnerAlias>,
    pub(super) mounted_locals: HashMap<String, Vec<NativeRouteFact>>,
    pub(super) mounted_local_calls: HashMap<String, Vec<super::mounted::MountedLocalCall>>,
    pub(super) mounted_local_parents: HashMap<String, Vec<(String, String)>>,
    pub(super) pending_roots: HashSet<NativeRouteFact>,
    pub(super) gaps: Vec<usize>,
    pub(super) local_gaps: Vec<GoLocalGap>,
    pub(super) calls: Vec<GoHelperCall>,
    pub(super) caller: Option<(Option<String>, String)>,
    pub(super) inlining: bool,
    pub(super) require_owner_alias: bool,
    pub(super) var_types: HashMap<String, (Option<String>, String)>,
    pub(super) returned_vars: HashSet<String>,
    pub(super) tracked_returns: HashSet<String>,
    pub(super) local_returns: super::returns::LocalReturnMap,
}

fn collect_helpers<'a>(root: Node<'a>, source: &str) -> HashMap<String, GoHelper<'a>> {
    let mut helpers = HashMap::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() != "function_declaration" {
            continue;
        }
        let (Some(name), Some(body)) = (
            child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range())),
            child.child_by_field_name("body"),
        ) else {
            continue;
        };
        let returns_router = super::returns::result_returns_router(child, source);
        let params = seed_params(child, source);
        if params
            .values()
            .any(|p| !matches!(p, RouterState::NotRouter))
            || returns_router
        {
            helpers.insert(
                name.to_string(),
                GoHelper {
                    params,
                    body,
                    returns_router,
                    unknown_return: false,
                },
            );
        }
    }
    helpers
}

fn parameter_routes(
    routes: &[NativeRouteFact],
    owners: Vec<(Option<String>, Option<usize>)>,
) -> std::collections::BTreeMap<usize, Vec<NativeRouteFact>> {
    let mut by_parameter = std::collections::BTreeMap::new();
    for (route, (_, slot)) in routes.iter().zip(owners) {
        if let Some(i) = slot {
            by_parameter
                .entry(i)
                .or_insert_with(Vec::new)
                .push(route.clone());
        }
    }
    by_parameter
}

impl WalkSink {
    pub(super) fn restore_owners(
        &mut self,
        mut previous: Vec<(Option<String>, Option<usize>)>,
        owner: Option<String>,
    ) {
        previous.extend(self.owners.drain(..).map(|(_, slot)| (owner.clone(), slot)));
        self.owners = previous;
    }
}

fn wrap_return_state(id: &str, state: RouterState, sink: &mut WalkSink) -> RouterState {
    if !sink.inlining
        && sink.returned_vars.contains(id)
        && matches!(
            state,
            RouterState::Prefix(_)
                | RouterState::PartialGroup(_)
                | RouterState::Returned(_, ReturnedKind::Known(_))
        )
    {
        sink.tracked_returns.insert(id.to_owned());
        RouterState::Parameter(RETURN_SLOT, Box::new(state))
    } else {
        state
    }
}

fn visit_var_spec(
    node: Node<'_>,
    source: &str,
    env: &mut HashMap<String, RouterState>,
    locals: &mut HashSet<String>,
    shadowed: &mut super::mounted_scope::ShadowedHistory,
    sink: &mut WalkSink,
) {
    let mut cursor = node.walk();
    let names: Vec<_> = node
        .children_by_field_name("name", &mut cursor)
        .filter_map(|n| source.get(n.byte_range()))
        .collect();
    let values = node.child_by_field_name("value");
    let states: Vec<_> = (0u32..)
        .take(names.len())
        .map(|i| match values {
            Some(v) => v.named_child(i).map_or(RouterState::NotRouter, |rhs| {
                let state = eval_receiver(rhs, source, env);
                if matches!(state, RouterState::NotRouter) {
                    if let Some(call_ref) =
                        super::mount_call::extract_router_call_ref(rhs, source, env, &sink.var_types)
                    {
                        return super::returns::resolve_returned(
                            rhs,
                            call_ref,
                            source,
                            &sink.local_returns,
                        );
                    }
                }
                state
            }),
            None => super::fields::declared_router(
                node.child_by_field_name("type")
                    .and_then(|t| source.get(t.byte_range()))
                    .unwrap_or(""),
            ),
        })
        .collect();
    for (name, state) in names.into_iter().zip(states) {
        let wrapped = wrap_return_state(name, state, sink);
        shadowed.shadow(name, sink);
        locals.insert(name.to_string());
        env.insert(name.to_string(), wrapped);
    }
}

// Evaluate every RHS before rebinding any LHS, including a swap of two routers.
fn assignment_bindings(
    left: Node<'_>,
    right: Node<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
    sink: &mut WalkSink,
) -> Vec<(String, RouterState, bool)> {
    let mut lc = left.walk();
    let mut rc = right.walk();
    let lhs = left
        .named_children(&mut lc)
        .filter(|n| n.kind() != "comment");
    let rhs = right
        .named_children(&mut rc)
        .filter(|n| n.kind() != "comment");
    lhs.zip(rhs)
        .filter_map(|(name, expr)| {
            if name.kind() != "identifier" {
                return None;
            }
            let id = &source[name.byte_range()];
            if let Some(ty) = super::fields::infer_expr_type(expr, source) {
                sink.var_types.insert(id.to_owned(), ty);
            }
            let mut state = eval_receiver(expr, source, env);
            if matches!(state, RouterState::NotRouter) {
                if let Some(call_ref) =
                    super::mount_call::extract_router_call_ref(expr, source, env, &sink.var_types)
                {
                    state = super::returns::resolve_returned(
                        expr,
                        call_ref,
                        source,
                        &sink.local_returns,
                    );
                }
            }
            let state = wrap_return_state(id, state, sink);
            let expr_owner = super::constructors::router_owner(expr, source, env);
            let same_router = expr_owner == Some(id);
            let binding = expr_owner
                .filter(|owner| *owner != id && expr.kind() != "identifier")
                .filter(|_| state.is_router())
                .map_or(state, |owner| RouterState::Inline(owner.to_owned()));
            Some((id.to_owned(), binding, same_router))
        })
        .collect()
}
