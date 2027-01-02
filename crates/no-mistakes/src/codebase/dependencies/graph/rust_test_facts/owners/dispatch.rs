//! Cargo-specific uncertainty that depends on other packages' parsed facts.
use super::super::{syntax, Package, WorkspaceDepGraph};
use super::{find_owner, FxHashMap, Path, PathBuf, TargetOwners};
use crate::fx::{fx_map, PathSet};

pub(super) fn bench_only_set(
    enabled: bool,
    bench_reached: PathSet,
    non_bench_reached: &PathSet,
) -> PathSet {
    if !enabled {
        return PathSet::default();
    }
    bench_reached
        .into_iter()
        .filter(|path| !non_bench_reached.contains(path))
        .collect()
}

pub(super) fn is_non_test_bench_target(
    target: &Path,
    owner: &Path,
    packages: &FxHashMap<PathBuf, Package>,
    graph: &WorkspaceDepGraph,
    failed_manifests_empty: bool,
) -> bool {
    failed_manifests_empty
        && packages
            .get(owner)
            .is_some_and(|pkg| pkg.is_non_test_bench_root(target, owner))
        && !graph.packages.get(owner).is_some_and(|meta| {
            meta.targets.iter().any(|entry| entry.entry == target)
                || meta.build_script.as_deref() == Some(target)
        })
}

// Parsed files are released before deferred fixture edges are materialized.
// Keep only providers and call sites that can affect dispatch.
pub(super) struct Attachment {
    file: PathBuf,
    owner: PathBuf,
    implicit: bool,
    formatter: bool,
    writer: bool,
    shadow: Option<usize>,
    argument: Option<usize>,
    write: Option<usize>,
    format: Option<usize>,
}

pub(super) fn collect(
    files: &FxHashMap<&Path, Option<syntax::Parsed>>,
    owners: &TargetOwners,
    packages: &FxHashMap<PathBuf, Package>,
    graph: &WorkspaceDepGraph,
) -> Vec<Attachment> {
    let mut aliases = fx_map();
    for (dependency, consumers) in &graph.reverse_deps {
        let Some(meta) = graph.packages.get(dependency) else {
            continue;
        };
        if meta.library_name == "anyhow"
            || syntax::macros::ROOTS.contains(&meta.library_name.as_str())
        {
            for consumer in consumers {
                aliases
                    .entry(consumer.as_path())
                    .or_insert_with(Vec::new)
                    .push(&meta.library_name);
            }
        }
    }
    // Visit every attachment before files without a unique owner are set aside.
    let attached = files
        .iter()
        .filter_map(|(&file, parsed)| {
            let source = parsed.as_ref()?;
            let dirs = owners.files.get(file);
            let fallback = dirs
                .is_none()
                .then(|| find_owner(file, owners, packages))
                .flatten();
            let dirs = dirs
                .into_iter()
                .flatten()
                .map(PathBuf::as_path)
                .chain(fallback);
            Some(dirs.map(move |owner| (file, owner, source)))
        })
        .flatten();
    let mut inputs = Vec::new();
    for (file, owner, source) in attached {
        let shadow = aliases
            .get(owner)
            .into_iter()
            .flatten()
            .filter_map(|name| {
                if *name == "anyhow" {
                    source.origins.errors
                } else {
                    source.macro_names.get(*name).copied()
                }
            })
            .min();
        let implicit = source.has_trait_impl || source.opaque_item;
        let argument = source
            .origins
            .assertions
            .into_iter()
            .chain(source.origins.errors)
            .min();
        let syntax::macros::Dispatch {
            writer,
            formatter,
            write_line: write,
            format_line: format,
        } = source.formatting;
        if implicit || formatter || writer || shadow.or(argument).or(write).or(format).is_some() {
            inputs.push(Attachment {
                file: file.to_owned(),
                owner: owner.to_owned(),
                implicit,
                formatter,
                writer,
                shadow,
                argument,
                write,
                format,
            });
        }
    }
    inputs
}

impl super::super::RustTestFacts {
    pub(in super::super) fn check_dispatch(&mut self) {
        let graph = &self.workspace_deps;
        let mut inputs = std::mem::take(&mut self.target_owners.dispatch);
        inputs.retain(|input| !self.bench_only_files.contains(&input.file));
        let mut implicit = PathSet::default();
        let mut writers = PathSet::default();
        let mut formatters = PathSet::default();
        for input in &inputs {
            for (provides, set) in [
                (input.implicit, &mut implicit),
                (input.writer, &mut writers),
                (input.formatter, &mut formatters),
            ] {
                if provides && !set.contains(&input.owner) {
                    set.extend(graph.transitive_dependents(&input.owner));
                }
            }
        }
        for input in inputs {
            let reachable = |set: &PathSet| {
                set.contains(&input.owner) || (graph.dependency_overrides && !set.is_empty())
            };
            let line = input
                .shadow
                .into_iter()
                .chain(input.argument.filter(|_| reachable(&implicit)))
                .chain(input.write.filter(|_| reachable(&writers)))
                .chain(input.format.filter(|_| reachable(&formatters)))
                .min();
            let Some(line) = line else { continue };
            let file = input.file;
            let owners = &mut self.target_owners;
            let mut why = syntax::macros::conditions::Why::default();
            if let Some(&(kind, line)) = owners.why.get(&file) {
                why.note(kind, line);
            }
            why.note(
                syntax::macros::conditions::Kind::UnjudgeableMacro,
                Some(line),
            );
            if let Some(reason) = why.get() {
                owners.why.insert(file.clone(), reason);
            }
            if owners.files.get(&file).is_some_and(|dirs| dirs.len() > 1) {
                owners.shared.insert(file);
                continue;
            }
            for target in self
                .test_module_targets
                .get_mut(&file)
                .into_iter()
                .flatten()
            {
                target.unjudgeable_macro = true;
                target.module_path = None;
                target.exact_tests.clear();
            }
            self.unresolved_fixture_readers.insert(file.clone());
            self.unjudgeable_test_macro_files.insert(file);
        }
    }
}
