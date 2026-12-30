use crate::codebase::dependencies::graph::rust_test_facts::{OrdinaryWorkspace, RouteScopes};
use std::path::Path;

type Handler = (PathBuf, String);

#[derive(Default)]
struct Target {
    imports: ScopedUseAliases,
    handlers: HashMap<Vec<String>, BTreeSet<Handler>>,
}

fn target_indexes(
    summaries: &BTreeMap<PathBuf, RustFileHttpSummary>,
    scopes: &mut RouteScopes,
) -> HashMap<PathBuf, Target> {
    let mut targets = HashMap::new();
    for (path, owners) in scopes {
        let sum = &summaries[path];
        // A loose source can resolve its own handlers but owns no other files.
        if owners.is_empty() {
            owners.push((path.clone(), Vec::new()));
        }
        for (root, module) in owners {
            let target = targets.entry(root.clone()).or_insert_with(Target::default);
            for (scope, imports) in &sum.scoped_use_aliases {
                let mut full = module.clone();
                full.extend_from_slice(&scope[sum.module.len()..]);
                target.imports.entry(full).or_default().merge(imports);
            }
            for key in sum.attr_routes.keys() {
                let mut full = module.clone();
                full.extend(key.split("::").map(str::to_owned));
                target
                    .handlers
                    .entry(full)
                    .or_default()
                    .insert((path.clone(), key.clone()));
            }
        }
    }
    targets
}

fn resolve_handler(
    workspace: &OrdinaryWorkspace,
    targets: &HashMap<PathBuf, Target>,
    root: &Path,
    lookup: &Lookup<'_>,
    path: &[String],
) -> Result<Option<Handler>, ()> {
    let target = &targets[root];
    let package = workspace
        .owner_dir(root)
        .map(|dir| &workspace.packages[dir]);
    let found = lookup
        .resolve(path, |full| {
            if let Some(local) = target.handlers.get(full) {
                return Some(Ok(local));
            }
            let (name, rest) = full.split_first()?;
            let pkg = package?;
            let library = if name == &pkg.library_name {
                pkg.library.as_ref()?
            } else {
                workspace
                    .packages
                    .get(pkg.dep_aliases.get(name)?)?
                    .library
                    .as_ref()?
            };
            // After crossing the crate boundary, crate:: and globs belong to
            // the library. Do not carry the caller's imports or block aliases.
            let library = targets.get(library)?;
            Lookup {
                scopes: &library.imports,
                scope: &[],
                block: None,
            }
            .resolve(rest, |key| library.handlers.get(key))
            .transpose()
        })?
        .transpose()?;
    match found {
        Some(set) if set.len() > 1 => Err(()),
        _ => Ok(found.and_then(|set| set.first().cloned())),
    }
}
