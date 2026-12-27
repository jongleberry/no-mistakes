fn resolve_root(args: &TraverseArgs, cwd: &Path) -> PathBuf {
    match &args.root {
        Some(path) => {
            if path.is_absolute() {
                path.clone()
            } else {
                cwd.join(path)
            }
        }
        None => cwd.to_path_buf(),
    }
}

fn validate_direction(
    direction: &Direction,
    entrypoints: &[Entrypoint],
    allow_deps_symbols: bool,
) -> Result<()> {
    if matches!(direction, Direction::Deps) && !allow_deps_symbols {
        for entrypoint in entrypoints {
            if entrypoint.symbol.is_some() && !matches!(entrypoint.node, NodeId::Symbol { .. }) {
                bail!(
                    "#symbol targeting (e.g. `file.mts#exportName`) is only supported \
                     in the `dependents` direction unless --symbols is enabled."
                );
            }
        }
    }
    Ok(())
}

pub fn traversal_needs_symbol_facts(args: &TraverseArgs) -> bool {
    args.include_symbols
        || args.file_symbols.iter().any(Option::is_some)
        || args.files.iter().enumerate().any(|(index, file)| {
            !args
                .file_entrypoints_are_structured
                .get(index)
                .copied()
                .unwrap_or(false)
                && parse_entrypoint(&file.display().to_string()).1.is_some()
        })
}

fn validate_entrypoint_roots(root: &Path, entries: &[Entrypoint], args: &TraverseArgs) -> Result<()> {
    for (entry, raw) in entries.iter().zip(&args.files) {
        if !matches!(entry.node, NodeId::Module(_)) {
            // Missing paths can have a working-directory fallback outside the root.
            let path = if entry.file.exists() || entry.file.starts_with(root) {
                &entry.file
            } else {
                raw
            };
            crate::config::require_in_root(root, path, "input file")?;
        }
    }
    Ok(())
}
