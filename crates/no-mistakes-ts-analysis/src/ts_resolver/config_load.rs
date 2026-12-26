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
    let mut inherited_paths: Option<TsConfigFound> = None;
    let mut inherited_base_url: Option<PathBuf> = None;
    let mut node_module_mode = None;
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
            continue;
        };
        unloaded.append(&mut base.unloaded);
        node_module_mode = base.node_module_mode.or(node_module_mode);
        if let Some(base_url) = &base.inner.base_url {
            inherited_base_url = Some(base_url.clone());
        }
        if base.paths_found {
            inherited_paths = Some(base);
        }
    }

    let base_url = own_base_url.or(inherited_base_url);
    if let Some(module) = v.pointer("/compilerOptions/module") {
        node_module_mode = Some(module.as_str().is_some_and(|value| {
            value.eq_ignore_ascii_case("node16") || value.eq_ignore_ascii_case("nodenext")
        }));
    }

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
            paths_found: true,
            node_module_mode,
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
            paths_found: true,
            node_module_mode,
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
        paths_found: false,
        node_module_mode,
        locations: None,
        unloaded,
    })
}
