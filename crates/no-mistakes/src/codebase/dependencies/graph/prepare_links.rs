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
            for link in inventory.symlink_paths() {
                let resolved = validated(link)
                    .or_else(|| link.canonicalize().ok())
                    .or_else(|| resolve_dangling_link(link));
                if let Some(target) = resolved.filter(|path| path.starts_with(root)) {
                    links.insert(link.to_path_buf(), target);
                }
            }
            Arc::new(Self {
                root: root.to_path_buf(),
                directory_links: inventory.non_file_path_entry_paths().into_iter().collect(),
                links,
                skip: skip.to_vec(),
            })
        });
        (!inputs.links.is_empty()).then(|| inputs.clone())
    }
}

fn resolve_dangling_link(link: &Path) -> Option<PathBuf> {
    let raw = std::fs::read_link(link).ok()?;
    let joined = if raw.is_absolute() {
        raw
    } else {
        link.parent()?.join(raw)
    };
    let normalized = crate::codebase::ts_resolver::normalize_path(&joined);
    let ancestor = normalized.ancestors().find(|p| p.exists())?;
    let rest = normalized.strip_prefix(ancestor).ok()?;
    Some(crate::codebase::ts_resolver::normalize_path(
        &ancestor.canonicalize().ok()?.join(rest),
    ))
}
