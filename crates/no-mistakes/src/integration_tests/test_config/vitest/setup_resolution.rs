use crate::codebase::ts_resolver::ImportResolution;
use crate::integration_tests::test_config::vitest::project_arrays::imports::import_sources;
use crate::integration_tests::types::VitestSetupDependency;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::BTreeSet;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

mod resource_candidates;
thread_local! {
    static NEED_DELETED_SETUP_PATHS: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

// Like the runner config source scope, this demand is local to synchronous
// preparation. Unscoped callers and other threads collect the full evidence.
pub(crate) struct SetupPathDemand(bool, PhantomData<std::rc::Rc<()>>);

impl SetupPathDemand {
    pub(crate) fn enter(deletions: bool) -> Self {
        Self(NEED_DELETED_SETUP_PATHS.replace(deletions), PhantomData)
    }
}

impl Drop for SetupPathDemand {
    fn drop(&mut self) {
        NEED_DELETED_SETUP_PATHS.set(self.0);
    }
}

// Hard safety limit for malformed import graphs; sources/ASTs are request-cached.
const MAX_RUNTIME_SETUP_MODULES: usize = 64;

pub(crate) fn resolve_setup_dependencies<'a>(
    dependencies: impl Iterator<Item = &'a mut VitestSetupDependency>,
    project_root: &Path,
    analysis_root: &Path,
    resolver: &dyn ImportResolution,
) {
    // Synthetic filename anchors resolution at `project_root` without reading config.
    let resolution_source = no_mistakes_invocation::RepoPath::resolve_os_path(
        project_root,
        ".no-mistakes-vitest-setup.ts",
    );
    for dependency in dependencies {
        dependency.resolution_base = project_root.to_path_buf();
        dependency.resolved_path = None;
        dependency.transitive_trigger_paths.clear();
        dependency
            .trigger_paths
            .retain(|path| !dependency.resolver_candidate_paths.contains(path));
        dependency.resolver_candidate_paths.clear();
        for specifier in &dependency.conservative_specifiers {
            let (target_path, candidates) =
                resolve_setup_specifier(specifier, &resolution_source, resolver);
            dependency.trigger_paths.extend(candidates.iter().cloned());
            dependency.resolver_candidate_paths.extend(candidates);
            if let Some(path) = target_path {
                let mut transitive = BTreeSet::new();
                runtime_setup_candidates(&path, analysis_root, resolver, &mut transitive);
                dependency.trigger_paths.extend(transitive.iter().cloned());
                dependency
                    .resolver_candidate_paths
                    .extend(transitive.iter().cloned());
                dependency.transitive_trigger_paths.extend(transitive);
            }
        }
        if let Some(specifier) = dependency.specifier.as_deref() {
            let (target_path, candidates) =
                resolve_setup_specifier(specifier, &resolution_source, resolver);
            dependency.trigger_paths.extend(candidates.iter().cloned());
            dependency.resolver_candidate_paths.extend(candidates);
            dependency.resolved_path = target_path;
        }
        // Only deleted-file fallback reads a resolved literal's transitive paths.
        // Conservative specifiers above also contribute ordinary trigger paths.
        if NEED_DELETED_SETUP_PATHS.get() {
            if let Some(path) = dependency.resolved_path.as_ref() {
                runtime_setup_candidates(
                    path,
                    analysis_root,
                    resolver,
                    &mut dependency.transitive_trigger_paths,
                );
            }
        }
    }
}

/// Vitest tries module resolution first, then treats an unresolved literal as
/// relative to its effective project root. Use the same prepared resolver for
/// both interpretations so visibility and deleted-file candidates stay shared.
fn resolve_setup_specifier(
    specifier: &str,
    source: &Path,
    resolver: &dyn ImportResolution,
) -> (Option<PathBuf>, BTreeSet<PathBuf>) {
    // Vitest loads setup entries by import even when the config emits CommonJS.
    let kind = ImportKind::Dynamic;
    let mut target_path = resolver.resolve_for_load(specifier, source, kind);
    let mut candidates = resolver.resolution_candidates_for_load(specifier, source, kind);
    if target_path.is_none()
        && !Path::new(specifier).is_absolute()
        && !specifier.starts_with("./")
        && !specifier.starts_with("../")
    {
        let relative = format!("./{specifier}");
        target_path = resolver.resolve_for_load(&relative, source, kind);
        candidates.extend(resolver.resolution_candidates_for_load(&relative, source, kind));
    }
    if target_path.is_none()
        && Path::new(specifier)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "json" | "jsonc" | "toml"))
    {
        let base = source.parent().unwrap_or(Path::new("."));
        let path = crate::codebase::ts_resolver::normalize_path(&base.join(specifier));
        candidates.insert(path.clone());
        return (Some(path), candidates);
    }
    candidates.retain(|candidate| is_runtime_module(candidate));
    (
        target_path.filter(|path| is_runtime_module(path)),
        candidates,
    )
}

/// Retain runtime import candidates for resolved setup modules too. A deleted
/// transitive helper no longer has a graph edge, so its canonical candidate is
/// needed to retain the owning project's bounded impact fallback.
fn runtime_setup_candidates(
    path: &Path,
    analysis_root: &Path,
    resolver: &dyn ImportResolution,
    candidates: &mut BTreeSet<PathBuf>,
) {
    let mut seen = BTreeSet::new();
    collect_runtime_setup_candidates(path, analysis_root, resolver, candidates, &mut seen);
}

fn collect_runtime_setup_candidates(
    path: &Path,
    analysis_root: &Path,
    resolver: &dyn ImportResolution,
    candidates: &mut BTreeSet<PathBuf>,
    seen: &mut BTreeSet<PathBuf>,
) {
    if seen.len() >= MAX_RUNTIME_SETUP_MODULES || !seen.insert(path.to_path_buf()) {
        return;
    }
    // Skip non-JS/TS runtime assets (e.g. JSON imports); caller recorded them as candidates.
    if !crate::codebase::dependencies::extract::is_indexable(path) {
        return;
    }
    let Ok(source) = crate::integration_tests::runner_config::read_request_source(path) else {
        return;
    };
    let _ =
        crate::integration_tests::runner_config::with_program(path, &source, |program, source| {
            candidates.extend(resource_candidates::paths(
                program,
                source,
                analysis_root,
                path,
            ));
            for (specifier, kind) in import_sources(program) {
                candidates.extend(
                    resolver
                        .resolution_candidates_for_load(&specifier, path, kind)
                        .into_iter()
                        .filter(|candidate| is_runtime_module(candidate)),
                );
                if let Some(dependency) = resolver
                    .resolve_for_load(&specifier, path, kind)
                    .filter(|path| is_runtime_module(path))
                {
                    collect_runtime_setup_candidates(
                        &dependency,
                        analysis_root,
                        resolver,
                        candidates,
                        seen,
                    );
                }
            }
        });
}

pub(crate) fn is_runtime_module(path: &Path) -> bool {
    !path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.ends_with(".d.ts") || name.ends_with(".d.mts") || name.ends_with(".d.cts")
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "setup_resolution/tests.rs"]
mod tests;
