impl LinkedInputs {
    // Use the frozen inventory for both query and planner projections. No
    // second inventory walk or resolver wrapper on the ordinary link-free path.
    pub(crate) fn prepare(
        sources: &crate::codebase::ts_source::SourceStore,
        root: &Path,
        skip: &[String],
        validated: impl Fn(&Path) -> Option<PathBuf>,
    ) -> Option<Arc<Self>> {
        let inventory = sources.inventory();
        if !inventory.has_symlinks {
            return None;
        }
        let inputs = sources.plan_links.get_or_init(|| {
            let mut links = crate::fx::fx_map();
            let directory_links: crate::fx::PathSet =
                inventory.non_file_path_entry_paths().into_iter().collect();
            for link in inventory.symlink_paths() {
                let raw = std::fs::read_link(link).ok();
                // pnpm may point back into a workspace. Canonicalizing first
                // would erase the installed dependency boundary.
                if directory_links.contains(link) && raw.as_deref().is_some_and(in_node_modules) {
                    continue;
                }
                let resolved = validated(link)
                    .or_else(|| link.canonicalize().ok())
                    .or_else(|| resolve_dangling_link(link, raw?));
                if let Some(target) = resolved.filter(|path| {
                    path.strip_prefix(root).is_ok_and(|relative| {
                        !directory_links.contains(link) || !in_node_modules(relative)
                    })
                }) {
                    links.insert(link.to_path_buf(), target);
                }
            }
            Arc::new(Self {
                root: root.to_path_buf(),
                directory_links,
                links,
                skip: skip.to_vec(),
            })
        });
        (!inputs.links.is_empty()).then(|| inputs.clone())
    }
}

fn in_node_modules(path: &Path) -> bool {
    path.iter().any(|part| part == "node_modules")
}

fn resolve_dangling_link(link: &Path, raw: PathBuf) -> Option<PathBuf> {
    let joined = if raw.is_absolute() {
        raw
    } else {
        link.parent()?.join(raw)
    };
    // Let the OS follow links before interpreting parent components.
    let ancestor = joined.ancestors().find(|p| p.exists())?;
    let rest = joined.strip_prefix(ancestor).ok()?;
    Some(crate::codebase::ts_resolver::normalize_path(
        &ancestor.canonicalize().ok()?.join(rest),
    ))
}
