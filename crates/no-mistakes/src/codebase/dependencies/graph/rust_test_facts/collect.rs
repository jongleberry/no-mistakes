use super::super::{Edge, EdgeKind, NodeId, PathInterner};
use super::modules::Modules;
use super::resolution::Resolver;
use super::uncertainty;
use super::{manifest_files, manifests, owners, test_modules};
use super::{InlineTest, RustTestFacts};
use crate::codebase::ts_source::SourceStore;
use crate::fx::fx_map;
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(crate) fn collect(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    interner: &PathInterner,
    plan_mode: bool,
) -> (RustTestFacts, Vec<Edge>) {
    let mut facts = RustTestFacts::default();
    let mut prep = manifest_files::prepare(root, files, sources, plan_mode, &mut facts);
    let (parsed, unowned) = owners::owned_files(
        owners::OwnershipInput {
            root,
            files,
            inventory: &prep.rust_inventory,
            roots: &prep.roots,
            external: &prep.external_targets,
            packages: &prep.crates,
            raw: &prep.raw,
        },
        &mut facts.target_owners,
        sources,
        plan_mode,
    );
    for (file, scan) in unowned.files {
        if let Some(scan) = scan {
            uncertainty::record_uncertain_scan(&mut facts, &file, &scan, None);
        } else {
            facts.failed.insert(file.clone());
            uncertainty::record_parse_failure(
                &mut facts,
                &file,
                sources.rust_parse_error_line(&file),
            );
        }
    }
    let inventory: PathSet = parsed.iter().map(|(file, _, _)| (*file).clone()).collect();
    let mut test_roots = facts.explicit_tests.clone();
    manifests::include_inferred_targets(&prep.crates, &parsed, &mut prep.roots, &mut test_roots);
    let modules = Modules::new(&parsed, &inventory, &prep.roots, plan_mode);
    if !test_roots.is_empty() {
        facts.test_helpers.extend(
            parsed
                .iter()
                .filter(|(file, _, _)| {
                    !prep.roots.contains(file.as_path())
                        && modules.only_test_roots(file, &test_roots)
                })
                .map(|(file, _, _)| (*file).clone()),
        );
    }
    let mut crate_names: FxHashMap<&str, Vec<&Path>> = fx_map();
    for pkg in prep.crates.values() {
        if let Some(library) = &pkg.library {
            crate_names
                .entry(pkg.library_name.as_str())
                .or_default()
                .push(library.as_path());
        }
    }
    let workspace_deps = prep.dependencies(root, sources);
    let dep_aliases_owned =
        test_modules::collect_dep_aliases(&workspace_deps, &prep.crates, modules.files);
    let dep_aliases: FxHashMap<(&Path, &str), &Path> = dep_aliases_owned
        .iter()
        .map(|(d, a, l)| ((d.as_path(), a.as_str()), *l))
        .collect();
    let mut edges = Vec::new();
    let resolver = Resolver {
        modules: &modules,
        packages: &prep.crates,
        crate_names: &crate_names,
        dep_aliases: &dep_aliases,
        plan_mode,
    };
    for (file, _, parsed) in &parsed {
        let Some(parsed) = parsed else {
            facts.failed.insert((*file).clone());
            uncertainty::record_parse_failure(
                &mut facts,
                file,
                sources.rust_parse_error_line(file),
            );
            continue;
        };
        if modules.test_module(file, parsed) {
            facts.test_only_modules.insert((*file).clone());
        }
        if !parsed.inline.is_empty() {
            facts.inline.insert(
                (*file).clone(),
                parsed
                    .inline
                    .iter()
                    .map(|test| InlineTest {
                        name: test.name.clone(),
                        line: test.line,
                        uses_parent: test.paths.iter().any(|path| {
                            resolver.resolve(path, file).is_some_and(|t| {
                                t.file == file.as_path() && t.inline == test.parent
                            })
                        }),
                    })
                    .collect(),
            );
        }
        for path in parsed
            .paths
            .iter()
            .chain(parsed.inline.iter().flat_map(|t| &t.paths))
        {
            if let Some(target) = resolver.resolve(path, file) {
                if file.as_path() != target.file {
                    edges.push((
                        NodeId::file_in(interner, file),
                        NodeId::file_in(interner, target.file),
                        EdgeKind::RustUse,
                    ));
                }
            }
        }
    }
    for (parent, child) in modules.attachments() {
        edges.push((
            NodeId::file_in(interner, parent),
            NodeId::file_in(interner, child),
            EdgeKind::RustMod,
        ));
    }
    test_modules::populate(
        &mut facts,
        workspace_deps,
        &prep.crates,
        &modules,
        (root, files, plan_mode),
        &mut edges,
        interner,
    );
    facts.crates = prep.crates;
    (facts, edges)
}
