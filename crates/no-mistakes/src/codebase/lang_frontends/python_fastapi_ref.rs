fn resolve_fastapi_ref<'a>(
    facts: &'a LangFactMap,
    names: &'a BTreeMap<PathBuf, Names>,
    modules: &'a Modules,
    mut source: &'a Path,
    target: &'a FastApiRouterRef,
) -> Option<(PathBuf, String)> {
    match target {
        FastApiRouterRef::Local(name) => Some((source.to_path_buf(), name.clone())),
        FastApiRouterRef::Qualified(q) => {
            let mut seen = BTreeSet::new();
            let mut qualified = q.as_str();
            loop {
                let (module, object) = qualified.rsplit_once('.')?;
                let provider = imported_file(facts, modules, names, source, module)?;
                let (owner, visible) = visible_provider(modules, names, provider, object)?;
                if visible.fastapi.routers.contains_key(object) {
                    return Some((owner.clone(), object.to_owned()));
                }
                if visible.uncertain.contains(object) || visible.uncertain.contains("*") {
                    return None;
                }
                // Resolve each re-export in the module that bound it.
                if !seen.insert((owner, object))
                    || visible
                        .alias_guards
                        .get(object)
                        .is_some_and(|guards| !visible_guards(guards, modules, names, owner))
                {
                    return None;
                }
                qualified = visible.aliases.get(object)?;
                source = owner;
            }
        }
        FastApiRouterRef::Unresolvable => None,
    }
}
