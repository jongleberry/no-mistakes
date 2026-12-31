fn load_tsconfig_inner(
    path: &Path,
    visited: &mut std::collections::HashSet<PathBuf>,
    sources: Option<&dyn crate::source_access::SourceAccess>,
    locate_paths: bool,
    // The folder of the entry config; `None` when `path` is that config.
    config_dir: Option<&Path>,
) -> Result<TsConfigFound> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("resolving {}", path.display()))?;

    if !visited.insert(canonical.clone()) {
        anyhow::bail!("tsconfig.extends cycle detected at {}", path.display());
    }

    let dir = path
        .parent()
        .context(format!("resolving parent directory for {}", path.display()))?
        .to_path_buf();
    let config_dir = config_dir.unwrap_or(&dir);

    let content = match sources {
        Some(sources) => sources
            .read_path(path)
            .map_err(|error| anyhow::anyhow!("reading {}: {}", path.display(), error))?,
        None => std::sync::Arc::<str>::from(
            std::fs::read_to_string(path).context(format!("reading {}", path.display()))?,
        ),
    };

    let parsed = jsonc_parser::parse_to_ast(
        &content,
        &jsonc_parser::CollectOptions::default(),
        &jsonc_parser::ParseOptions::default(),
    )
    .map_err(|e| anyhow::anyhow!("parsing {}: {e}", path.display()))?;
    let own_paths = parsed
        .value
        .as_ref()
        .and_then(jsonc_parser::ast::Value::as_object)
        .and_then(|root| last_object_property(root, "compilerOptions"))
        .and_then(|compiler_options| last_object_property(compiler_options, "paths"))
        .map(|paths| collect_path_mappings(paths, &content, path, locate_paths));
    let v = parsed
        .value
        .map(serde_json::Value::from)
        .unwrap_or(serde_json::Value::Null);
    let own_base_url = v
        .get("compilerOptions")
        .and_then(|co| co.get("baseUrl"))
        .and_then(|p| p.as_str())
        .map(|base_url| resolve_config_path(base_url, &dir, config_dir));

    // For an `extends` array, TS 5.0 applies the entries left-to-right; the
    // rightmost definition wins for any given property. `paths` and `baseUrl`
    // inherit independently, so a later config that only defines `baseUrl` must
    // not discard earlier `paths`.
    let mut emit = EmitOptions::default();
    let mut missing_base = false;
    let mut root_dirs = None;
    let mut module_suffixes = None;
    let mut custom_conditions: Option<Vec<String>> = None;
    let mut inherited_paths: Option<TsConfigFound> = None;
    let mut inherited_base_url: Option<PathBuf> = None;
    let mut unloaded = Vec::new();
    for raw in extends_list(&v, path)? {
        let entry = Extends { path, dir: &dir, raw };
        let Some(mut base) = load_base(
            &entry,
            visited,
            sources,
            locate_paths,
            config_dir,
            &mut unloaded,
        )?
        else {
            emit.missing_base();
            missing_base = true;
            custom_conditions = None;
            root_dirs = None;
            continue;
        };
        if base.missing_base {
            missing_base = true;
            custom_conditions = None;
            root_dirs = None;
        }
        if base.root_dirs.is_some() {
            root_dirs = base.root_dirs.take();
        }
        emit.overlay(base.emit.clone());
        if base.module_suffixes.is_some() {
            module_suffixes = base.module_suffixes.take();
        }
        if let Some(later) = base.custom_conditions.take() {
            custom_conditions = Some(later);
        }
        unloaded.append(&mut base.unloaded);
        if let Some(base_url) = &base.inner.base_url {
            inherited_base_url = Some(base_url.clone());
        }
        if base.paths_found {
            inherited_paths = Some(base);
        }
    }

    if let Some(values) = v.pointer("/compilerOptions/rootDirs") {
        root_dirs = Some(values.as_array().into_iter().flatten()
            .filter_map(|value| value.as_str())
            .map(|value| resolve_config_path(value, &dir, config_dir))
            .collect());
    }
    emit.read(&v);
    if let Some(value) = v.pointer("/compilerOptions/moduleSuffixes") {
        module_suffixes = Some(parse_module_suffixes(value, path).map_err(anyhow::Error::msg)?);
    }
    if let Some(own) = read_custom_conditions(&v) {
        custom_conditions = Some(own);
    }
    let base_url = own_base_url.or(inherited_base_url);

    // Child defines its own paths (even if empty). An explicit `paths: {}`
    // overrides any paths from the extends chain, but not an inherited baseUrl.
    if let Some((paths, locations)) = own_paths {
        let paths_dir = dir.clone();
        visited.remove(&canonical);
        return Ok(TsConfigFound {
            inner: TsConfig {
                dir,
                paths,
                paths_dir,
                base_url,
            },
            emit,
            missing_base,
            root_dirs,
            module_suffixes,
            custom_conditions,
            paths_found: true,
            locations,
            unloaded,
        });
    }

    if let Some(base) = inherited_paths {
        visited.remove(&canonical);
        return Ok(TsConfigFound {
            inner: TsConfig {
                dir,
                paths: base.inner.paths,
                paths_dir: base.inner.paths_dir,
                base_url,
            },
            emit,
            missing_base,
            root_dirs,
            module_suffixes,
            custom_conditions,
            paths_found: true,
            locations: base.locations,
            unloaded,
        });
    }

    visited.remove(&canonical);
    Ok(TsConfigFound {
        inner: TsConfig {
            dir: dir.clone(),
            paths: vec![],
            paths_dir: dir,
            base_url,
        },
        emit,
        missing_base,
        root_dirs,
        module_suffixes,
        custom_conditions,
        paths_found: false,
        locations: None,
        unloaded,
    })
}
