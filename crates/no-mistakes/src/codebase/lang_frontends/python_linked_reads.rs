use super::{LangFactMap, Names, PythonLayout, SourceStore};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) fn project(
    sources: &SourceStore,
    layout: &PythonLayout<'_>,
    facts: &mut LangFactMap,
    bindings: &BTreeMap<PathBuf, Names>,
) {
    if let Some(links) = sources
        .plan_links
        .get()
        .filter(|l| !l.directory_links.is_empty())
    {
        let roots: std::collections::BTreeSet<_> = facts.import_roots.values().flatten().collect();
        for (path, file) in &mut facts.files {
            layout.add_testpath_links(path, &mut file.runtime_links);
            if let Some(scope) = bindings.get(path) {
                for data in &scope.package_data {
                    for base in &roots {
                        let written =
                            crate::codebase::ts_resolver::normalize_path(&base.join(data));
                        let targets = links.project_walk(&written, false, |link| {
                            file.runtime_links.push(link.to_owned());
                        });
                        file.runtime_files.extend(targets);
                    }
                }
            }
        }
    }
}
