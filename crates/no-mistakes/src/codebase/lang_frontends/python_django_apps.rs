use super::{LangFactMap, Names};
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Installed {
    pub(super) dirs: BTreeSet<PathBuf>,
    pub(super) unknown: bool,
}

pub(super) fn resolve(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    package: &str,
    apps: &BTreeSet<String>,
) -> Installed {
    let mut installed = Installed::default();
    let roots = facts.import_roots.get(package).into_iter().flatten();
    for entry in apps {
        let mut matched = false;
        let config = entry.rsplit_once('.').and_then(|(module, class)| {
            let module = module.replace('.', "/");
            roots.clone().find_map(|root| {
                let base = RepoPath::resolve_os_path(root, &module);
                [base.with_extension("py"), base.join("__init__.py")]
                    .into_iter()
                    .find_map(|path| {
                        let scope = names.get(&path)?;
                        scope.django.configs.get(class)
                    })
            })
        });
        let app = config
            .map_or(entry.as_str(), String::as_str)
            .replace('.', "/");
        for root in roots.clone() {
            let dir = RepoPath::resolve_os_path(root, &app);
            // Namespace packages need no __init__.py. Use the ordered inventory
            // to find a Python source under the directory without scanning disk.
            if facts
                .files
                .range(dir.clone()..)
                .next()
                .is_some_and(|(path, file)| {
                    path.starts_with(&dir) && file.package.as_deref() == Some(package)
                })
            {
                installed.dirs.insert(dir);
                matched = true;
            }
        }
        installed.unknown |= !matched;
    }
    installed
}
