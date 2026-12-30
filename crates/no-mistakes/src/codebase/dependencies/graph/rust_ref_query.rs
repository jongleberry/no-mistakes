fn lang_name_files(
    facts: &LangFactMap,
    kind: EdgeKind,
    declaration: &Path,
    name: &str,
    linked: &BTreeSet<PathBuf>,
    python: &mut crate::codebase::lang_frontends::PythonMethodResolver,
    symbols: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
) -> BTreeSet<PathBuf> {
    let mut sources = BTreeSet::new();
    let Some(target) = facts.files.get(declaration) else {
        return sources;
    };
    if kind == EdgeKind::PythonReference {
        if let Some(method) = crate::codebase::lang_frontends::python_method_target(
            facts, declaration, name,
        ) {
            let matches = python.resolve(facts, &method);
            sources.extend(
                matches
                    .certain
                    .iter()
                    .filter(|use_| use_.file != declaration)
                    .map(|use_| use_.file.clone()),
            );
            if name.contains('.') {
                return sources;
            }
        }
    }
    // A package function and a receiver method can share a name. In that case
    // also collect conservative method references from the exported-name lookup.
    if kind == EdgeKind::GoReference {
        if let Some(names) = target
            .go_names
            .as_ref()
            .filter(|n| n.declarations.contains(name))
        {
            sources = go_name_files(facts, target, &names.namespace, name, linked);
            if !names.go_methods.contains(name) {
                return sources;
            }
        }
    }
    if !facts
        .declarations
        .get(name)
        .is_some_and(|paths| paths.contains(declaration))
    {
        return sources;
    }
    // A selector or interface member can refer to a receiver method. A
    // qualified type such as testing.T cannot. Keep package-level uses above.
    let method = kind == EdgeKind::GoReference
        && target
            .go_names
            .as_ref()
            .is_some_and(|n| n.go_methods.contains(name));
    for file in linked.iter().filter_map(|path| facts.files.get(path)) {
        if file.path == declaration
            || (method
                && file
                    .go_names
                    .as_ref()
                    .is_some_and(|n| !n.go_fields.contains(name)))
            || (kind != EdgeKind::PythonReference
                && !file.references.iter().any(|item| item == name))
        {
            continue;
        }
        let matched = if kind == EdgeKind::RustUse {
            rust_name_matches(facts, file, target, name)
        } else {
            symbols.is_some_and(|s| same_jvm_namespace(file, target, name, kind, s))
                || reference_target_allowed(kind, facts, file, target, name, (&[], &[]))
                || rust_name_is_open(kind, facts, file, target, name)
        };
        if matched {
            sources.insert(file.path.clone());
        }
    }
    sources
}

fn rust_name_matches(
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    name: &str,
) -> bool {
    let fallback = || {
        reference_target_allowed(EdgeKind::RustUse, facts, file, target, name, (&[], &[]))
            || rust_name_is_open(EdgeKind::RustUse, facts, file, target, name)
    };
    let (Some(src_members), Some(dst_members)) = (
        facts.rust_members.get(&file.path),
        facts.rust_members.get(&target.path),
    ) else {
        return fallback();
    };
    if !src_members.mounted || !dst_members.mounted {
        return fallback();
    }
    if target
        .re_exports
        .iter()
        .any(|item| item.exported == name && !item.resolved)
    {
        return fallback();
    }
    // A Cargo override makes the package closure open. A written path
    // still identifies a candidate for the reference-only projection.
    let unraw = name.strip_prefix("r#").unwrap_or(name);
    if src_members.has_named_item(&target.path, unraw) {
        return true;
    }
    let source_pkgs = compiling_packages(EdgeKind::RustUse, facts, file, &[]);
    let target_pkgs = compiling_packages(EdgeKind::RustUse, facts, target, &[]);
    if name_match(facts, source_pkgs.as_deref(), target_pkgs.as_deref()) == NameMatch::Open {
        return fallback();
    }
    if dst_members.has_impl_member(name)
        && Written::new(facts, file).impl_proven_with(
            target,
            Some(dst_members),
            name,
            false,
            src_members.has_written_after(name),
        )
    {
        return true;
    }
    if dst_members.has_impl_method(name) && src_members.method_calls.contains(name) {
        return fallback();
    }
    if file.capture_lines.contains_key(name) || src_members.has_opaque_ref(name) {
        return fallback();
    }
    rust_name_is_open(EdgeKind::RustUse, facts, file, target, name)
}

include!("rust_symbol_dependents.rs");
