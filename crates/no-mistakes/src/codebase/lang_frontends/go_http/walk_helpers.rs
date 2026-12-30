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
        let returns_router = child
            .child_by_field_name("result")
            .and_then(|r| source.get(r.byte_range()))
            .is_some_and(is_router_type);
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

// Evaluate every RHS before rebinding any LHS, including a swap of two routers.
fn assignment_bindings(
    left: Node<'_>,
    right: Node<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
) -> Vec<(String, RouterState)> {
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
            let state = eval_receiver(expr, source, env);
            let binding = super::constructors::router_owner(expr, source, env)
                .filter(|owner| *owner != id && expr.kind() != "identifier")
                .filter(|_| matches!(state.concrete(), RouterState::Prefix(_)))
                .map_or(state, |owner| RouterState::Inline(owner.to_owned()));
            Some((id.to_owned(), binding))
        })
        .collect()
}
