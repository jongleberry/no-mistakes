type OwnCalls<'a> = (
    &'a Path,
    bool,
    (bool, bool),
    (PathBuf, bool, bool),
    Vec<PathBuf>,
    Vec<FetchOccurrence>,
);

fn store_own_calls(
    cache: &mut Cache,
    visited: &mut HashSet<(PathBuf, bool, bool)>,
    fetches: &mut Vec<FetchOccurrence>,
    call: OwnCalls<'_>,
    mut walk: impl FnMut(
        &Path,
        &mut Cache,
        &mut HashSet<(PathBuf, bool, bool)>,
        &mut Vec<FetchOccurrence>,
    ) -> Result<()>,
) -> Result<bool> {
    let (abs_path, is_client, inherited, arrival_key, imports, own_fetches) = call;
    let (inherited_is_client, inherited_is_route_handler) = inherited;
    cache
        .imports
        .insert(abs_path.to_path_buf(), imports.clone());
    let cached = CachedFile {
        is_client,
        fetches: own_fetches.clone(),
    };
    cache.files.insert(arrival_key, cached.clone());
    if cached.is_client != inherited_is_client {
        cache.files.insert(
            (
                abs_path.to_path_buf(),
                is_client,
                inherited_is_route_handler,
            ),
            cached,
        );
    }
    if !resolved_side_is_new(visited, abs_path, is_client, inherited) {
        return Ok(is_client);
    }
    fetches.extend(own_fetches);
    for import in imports {
        walk(&import, cache, visited, fetches)?;
    }
    Ok(is_client)
}

fn analyze_file_inner(
    path: &Path,
    root: &Path,
    visited: &mut HashSet<(PathBuf, bool, bool)>,
    fetches: &mut Vec<FetchOccurrence>,
    cache: &mut Cache,
    inherited: (bool, bool),
) -> Result<bool> {
    let (inherited_is_client, inherited_is_route_handler) = inherited;
    if !path.exists() {
        return Ok(false);
    }
    let abs_path = path.canonicalize()?;
    let visit_key = (
        abs_path.clone(),
        inherited_is_client,
        inherited_is_route_handler,
    );
    if !visited.insert(visit_key) {
        return Ok(false);
    }
    let cache_key = (
        abs_path.clone(),
        inherited_is_client,
        inherited_is_route_handler,
    );
    if let Some(cached_file) = cache.files.get(&cache_key).cloned() {
        if !resolved_side_is_new(
            visited,
            &abs_path,
            cached_file.is_client,
            (inherited_is_client, inherited_is_route_handler),
        ) {
            return Ok(cached_file.is_client);
        }
        // Own calls only. Imports are walked per route, so one call site is counted once per side.
        fetches.extend(cached_file.fetches);
        let imports = cache.imports.get(&abs_path).cloned().unwrap_or_default();
        for import in imports {
            analyze_file_inner(
                &import,
                root,
                visited,
                fetches,
                cache,
                (cached_file.is_client, inherited_is_route_handler),
            )?;
        }
        return Ok(cached_file.is_client);
    }
    let source = crate::codebase::ts_source::SourceStore::read_prepared_or_open(None, &abs_path)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let rel_file = relative_string(root, &abs_path);
    let mut own_fetches = Vec::new();
    let (is_client, imports) = ast::with_program(path, &source, |program, _| -> Result<_> {
        let has_use_server_directive = program
            .directives
            .iter()
            .any(|directive| directive.directive == "use server");
        let has_use_client_directive = program
            .directives
            .iter()
            .any(|directive| directive.directive == "use client");
        let is_client = !inherited_is_route_handler
            && !has_use_server_directive
            && (inherited_is_client || has_use_client_directive);
        let mut visitor = FetchVisitor::new(
            &source,
            rel_file.as_str(),
            is_client,
            inherited_is_route_handler,
        );
        visitor.visit_program(program);
        own_fetches.extend(visitor.fetches);
        let referenced_identifiers = collect_identifier_references(program);
        let imports =
            collect_runtime_imports_from_program(&abs_path, program, &referenced_identifiers);
        Ok((is_client, imports))
    })??;
    #[rustfmt::skip]
    let call = (abs_path.as_path(), is_client, inherited, cache_key, imports, own_fetches);
    let mut walk = |import: &Path, cache: &mut _, visited: &mut _, fetches: &mut _| {
        analyze_file_inner(
            import,
            root,
            visited,
            fetches,
            cache,
            (is_client, inherited_is_route_handler),
        )?;
        Ok(())
    };
    store_own_calls(cache, visited, fetches, call, &mut walk)
}
