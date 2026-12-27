const FACTORY: &str = "<factory-result>";

enum Receiver {
    Verified,
    Factory,
}

impl Names {
    fn route_alias(&self, name: &str) -> Option<&str> {
        if self.factories.contains(name) {
            Some(FACTORY)
        } else {
            self.aliases.get(name).map(String::as_str)
        }
    }
}

struct Router {
    receiver: String,
    guards: StarGuard,
    warn_unverified: bool,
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
) -> Option<Receiver> {
    let mut receiver = router.receiver.as_str();
    let mut guards = router.guards.as_slice();
    let mut seen = BTreeSet::new();
    'resolve: loop {
        for (local, _, stars) in guards.iter().rev() {
            if let Some((provider, scope)) = star_alias(modules, names, source, local, stars)? {
                if !seen.insert((provider, local.as_str())) {
                    return None;
                }
                source = provider;
                receiver = scope.route_alias(local)?;
                guards = scope
                    .alias_guards
                    .get(local)
                    .and_then(|paths| paths.first())
                    .map_or(&[], Vec::as_slice);
                continue 'resolve;
            }
        }
        if local_router(receiver) {
            return Some(Receiver::Verified);
        }
        if receiver == FACTORY {
            return Some(Receiver::Factory);
        }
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
        receiver = visible.route_alias(object)?;
        guards = visible
            .alias_guards
            .get(object)
            .and_then(|paths| paths.first())
            .map_or(&[], Vec::as_slice);
        source = owner;
    }
}

fn link_routes(
    facts: &mut LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    scope: &Names,
    gaps: &mut Vec<(PathBuf, String)>,
) {
    for (router, line, handler) in &scope.unreadable_paths {
        if let Some(Receiver::Verified) = imported_router(facts, names, modules, source, router) {
            gaps.push((source.to_owned(), format!(
                "Cannot resolve the HTTP decorator path for {handler} on line {line}. HTTP callers may be missing. Use a same-file string constant or run package tests."
            )));
        }
    }
    if scope.imported_routes.is_empty() {
        return;
    }
    let mut routes = Vec::new();
    let mut unresolved = BTreeMap::new();
    for (receiver, route) in &scope.imported_routes {
        let resolved = imported_router(facts, names, modules, source, receiver);
        if matches!(resolved, Some(Receiver::Verified)) {
            routes.push(route.clone());
        } else if receiver.warn_unverified || matches!(resolved, Some(Receiver::Factory)) {
            unresolved.insert(route.line, &route.handler);
        }
    }
    for route in &routes {
        unresolved.remove(&route.line);
    }
    for (line, handler) in unresolved {
        gaps.push((source.to_owned(), format!(
            "Cannot verify the HTTP decorator receiver for {handler} on line {line}. HTTP callers may be missing. Use a direct framework constructor or run package tests."
        )));
    }
    if routes.is_empty() {
        return;
    }
    if let Some(file) = facts.files.get_mut(source) {
        file.routes.extend(routes);
        file.routes.sort();
        file.routes.dedup();
    }
}
