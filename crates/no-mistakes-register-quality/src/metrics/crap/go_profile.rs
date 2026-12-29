use super::{relative_slash_path, BTreeMap, LineCoverage, Path, PathBuf, SourceStore};
use no_mistakes_core::codebase::lang_frontends::go_folder_import_path;
use std::collections::BTreeSet;

pub(super) fn load(
    root: &Path,
    inventory: &[PathBuf],
    sources: &SourceStore,
    inputs: &[String],
    reports: &no_mistakes_core::codebase::rules::lcov_reports::Reports<'_>,
) -> LineCoverage {
    let files = std::cell::OnceCell::new();
    let mut unusable = BTreeSet::new();
    let mut coverage = LineCoverage::from_reports(
        &no_mistakes_invocation::RepoPath::slash_os_display(root),
        inputs.iter().map(|input| {
            (
                input.as_str(),
                read_lcov(root, input, sources, |file| {
                    files
                        .get_or_init(|| Paths::index(root, inventory, sources))
                        .resolve(file, &mut unusable)
                }),
            )
        }),
        |name, file, lines| reports.reconcile(name, file, lines),
    );
    coverage.mark_unusable(unusable);
    coverage
}

#[derive(Default)]
struct Paths {
    known: BTreeMap<String, BTreeSet<String>>,
    unresolved: BTreeSet<String>,
}

impl Paths {
    fn index(root: &Path, inventory: &[PathBuf], sources: &SourceStore) -> Self {
        let mut folders = BTreeMap::new();
        let mut paths = Self::default();
        for file in inventory
            .iter()
            .filter(|file| file.extension().is_some_and(|ext| ext == "go"))
        {
            let (Some(folder), Some(name)) =
                (file.parent(), file.file_name().and_then(|n| n.to_str()))
            else {
                continue;
            };
            let local = relative_slash_path(root, file);
            paths
                .known
                .entry(local.clone())
                .or_default()
                .insert(local.clone());
            if let Some(package) = folders
                .entry(folder)
                .or_insert_with(|| go_folder_import_path(folder, root, sources, &mut Vec::new()))
            {
                paths
                    .known
                    .entry(format!("{package}/{name}"))
                    .or_default()
                    .insert(local);
            } else {
                paths.unresolved.insert(local);
            }
        }
        paths.add_outer_collisions(root, sources);
        paths
    }

    // An ancestor manifest can disprove uniqueness, but must never turn a
    // suffix-only match into credited coverage. Only inspect ancestors whose
    // intervening directory names agree with the import path.
    fn add_outer_collisions(&mut self, root: &Path, sources: &SourceStore) {
        if self.unresolved.is_empty() {
            return;
        }
        let mut packages = BTreeMap::new();
        for (key, locals) in &mut self.known {
            for (offset, _) in key.match_indices('/') {
                let Some(local) = self.unresolved.get(&key[offset + 1..]) else {
                    continue;
                };
                let package = &key[..offset];
                let Some(boundary) = module_boundary(root, package) else {
                    continue;
                };
                let outer = packages.entry(boundary).or_insert_with(|| {
                    go_folder_import_path(root, boundary, sources, &mut Vec::new())
                });
                if outer.as_deref() == Some(package) {
                    locals.insert(local.clone());
                }
            }
        }
    }

    fn resolve(&self, file: &str, unusable: &mut BTreeSet<String>) -> Option<String> {
        if let Some(locals) = self.known.get(file) {
            if locals.len() == 1 {
                return locals.first().cloned();
            }
            unusable.extend(locals.iter().cloned());
            return None;
        }
        // Without a known match, suffixes flag unusable coverage as before.
        for (offset, _) in file.match_indices('/') {
            if let Some(local) = self.unresolved.get(&file[offset + 1..]) {
                unusable.insert(local.clone());
            }
        }
        Some(file.to_owned())
    }
}

// Leave at least one component for the module declaration.
fn module_boundary<'a>(root: &'a Path, mut package: &str) -> Option<&'a Path> {
    let mut boundary = root;
    while let Some((rest, name)) = package.rsplit_once('/') {
        if boundary.file_name() != Some(name.as_ref()) {
            break;
        }
        boundary = boundary.parent()?;
        package = rest;
    }
    (boundary != root).then_some(boundary)
}

/// Invalid UTF-8 is tolerated (the parser reports it); any other read failure is `None`.
fn read_lcov(
    root: &Path,
    file: &str,
    sources: &SourceStore,
    resolve_go: impl FnMut(&str) -> Option<String>,
) -> Option<Vec<u8>> {
    let path = sources.validated_regular_path(
        root,
        &no_mistakes_core::config::resolve(root, Path::new(file)),
    )?;
    match sources.read_path(&path) {
        Ok(text) => no_mistakes_rules_quality::crap::profiles::as_lcov(&text, resolve_go),
        Err(error) => error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<std::string::FromUtf8Error>())
            .map(|invalid| invalid.as_bytes().to_vec()),
    }
}
