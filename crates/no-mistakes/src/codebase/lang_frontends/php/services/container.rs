use super::{LangFactMap, Services, SourceStore};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn load(
    root: &Path,
    loaded: &mut BTreeMap<PathBuf, (Services, Result<()>)>,
    facts: &mut LangFactMap,
    sources: &SourceStore,
) -> BTreeSet<PathBuf> {
    let mut pending: Vec<_> = [
        "services.yaml",
        "services.yml",
        "services_test.yaml",
        "services_test.yml",
    ]
    .map(|name| RepoPath::resolve_os_path(root, &format!("config/{name}")))
    .into_iter()
    .filter(|path| facts.files.contains_key(path))
    .collect();
    let mut seen = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if seen.contains(&path) {
            continue;
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = loaded.entry(path.clone()) {
            let Some(source) = reread_source(sources, &path) else {
                continue;
            };
            let mut services = Services::default();
            let parsed = services.parse(&path, &source, facts);
            let file = facts.files.get_mut(&path).expect("queued inventory file");
            file.resolved_imports
                .extend(services.imports.iter().cloned());
            file.resolved_imports.append(&mut services.classes);
            entry.insert((services, parsed));
        }
        pending.extend(loaded[&path].0.imports.iter().cloned());
        seen.insert(path);
    }
    seen
}
