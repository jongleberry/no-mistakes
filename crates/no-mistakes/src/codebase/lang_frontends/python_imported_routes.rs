struct Router {
    receiver: String,
    wildcard: Option<(String, Vec<String>)>,
}

fn local_router(receiver: &str) -> bool {
    matches!(
        receiver,
        "<router>" | "flask.current_app" | "flask" | "fastapi"
    )
}

// A view may import an app constructed in another module. Follow only
// resolved bindings. A same-named declaration cannot establish a route.
fn imported_router<'a>(
    facts: &'a LangFactMap,
    names: &'a BTreeMap<PathBuf, Names>,
    modules: &'a Modules,
    mut source: &'a Path,
    router: &'a Router,
) -> Option<()> {
    let mut receiver = router.receiver.as_str();
    if let Some((local, stars)) = &router.wildcard {
        if let Some((provider, scope)) = star_alias(modules, names, source, local, stars)? {
            source = provider;
            receiver = scope.aliases.get(local)?;
        }
    }
    let mut seen = BTreeSet::new();
    while !local_router(receiver) {
        let (module, object) = receiver.rsplit_once('.')?;
        let provider = imported_file(facts, modules, names, source, module)?;
        if !seen.insert((provider, object)) {
            return None;
        }
        let scope = names.get(provider)?;
        let start = scope.bound.get(object).copied().unwrap_or_default();
        let (owner, visible) =
            star_alias(modules, names, provider, object, scope.stars.get(start..)?)?
                .unwrap_or((provider, scope));
        receiver = visible.aliases.get(object)?;
        source = owner;
    }
    Some(())
}

fn link_routes(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    scope: &Names,
) {
    if scope.imported_routes.is_empty() {
        return;
    }
    let routes: Vec<_> = scope
        .imported_routes
        .iter()
        .filter(|(receiver, _)| imported_router(facts, names, modules, source, receiver).is_some())
        .map(|(_, route)| route.clone())
        .collect();
    if routes.is_empty() {
        return;
    }
    if let Some(file) = facts.files.get_mut(source) {
        if file.routes.is_empty() {
            file.routes = super::http::with_django(&file.route_handlers, routes);
        } else {
            file.routes.extend(routes);
            file.routes.sort();
            file.routes.dedup();
        }
    }
}
