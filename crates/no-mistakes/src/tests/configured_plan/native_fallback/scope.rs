use super::super::native_fallback_lang as lang;
use super::{
    dotnet, dotnet_fallback_tests, slash_path, swift_manifest_fallback_tests, NativeFallbackScope,
    NoMistakesConfig, Path, PathBuf, TestFramework as F,
};
use no_mistakes::codebase::lang_frontends::GoModuleBoundaries;
use no_mistakes::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(super) fn scoped_tests(
    scope: NativeFallbackScope<'_>,
    trigger_file: &Path,
    owners: &mut super::super::dotnet_owners::Owners,
) -> Vec<PathBuf> {
    match scope.framework {
        F::Swift => swift_manifest_fallback_tests(
            scope.root,
            trigger_file,
            scope.all_tests,
            scope.discovered,
        ),
        F::Dotnet => {
            let fallback = dotnet_fallback_tests(
                scope.root,
                scope.config,
                trigger_file,
                scope.all_tests,
                scope.discovered,
                scope.dotnet_facts,
            );
            if !fallback.files.is_empty() {
                owners.projects.extend(fallback.projects);
            }
            fallback.files
        }
        F::Playwright | F::Vitest | F::Jest | F::Bun | F::Node => Vec::new(),
        _ => lang::language_fallback_tests(
            scope.framework,
            scope.root,
            scope.config,
            trigger_file,
            scope.links,
            scope.all_tests,
            scope.discovered,
        ),
    }
}

pub(super) fn is_native_change(
    framework: F,
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &SourceStore,
    go_module_boundaries: Option<&GoModuleBoundaries>,
) -> bool {
    let rel = slash_path(rel);
    match framework {
        F::Dotnet => {
            rel.ends_with(".csproj")
                || dotnet::is_configured_solution(root, config, &rel)
                || matches!(
                    rel.rsplit('/').next(),
                    Some(
                        "Directory.Build.props"
                            | "Directory.Build.targets"
                            | "NuGet.config"
                            | "global.json"
                    )
                )
                || (rel.ends_with(".cs") && !dotnet::is_test_path(&rel))
        }
        F::Swift => {
            let file = Path::new(&rel);
            rel.rsplit('/')
                .next()
                .is_some_and(no_mistakes::codebase::swift::is_swift_manifest_name)
                || no_mistakes::codebase::swift::is_xcode_manifest_path(file)
                || (rel.ends_with(".swift")
                    && !rel.split('/').any(|p| p.eq_ignore_ascii_case("tests")))
        }
        F::Playwright | F::Vitest | F::Jest | F::Bun | F::Node => false,
        _ => lang::is_language_native_change_with_boundaries(
            framework,
            root,
            config,
            &rel,
            sources,
            go_module_boundaries,
        ),
    }
}

#[cfg(test)]
pub(super) fn is_native_source_or_project_change(
    framework: F,
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &SourceStore,
) -> bool {
    is_native_change(framework, root, config, rel, sources, None)
}

pub(super) fn untraced_native_changes(
    scope: NativeFallbackScope<'_>,
    changed_and_deleted: [&[PathBuf]; 2],
    selected_map: &BTreeMap<PathBuf, super::SelectedTest>,
    extra_traced_changed_files: &HashSet<String>,
) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
    if !lang::is_native_framework(scope.framework) {
        return BTreeMap::new();
    }
    let mut traced: HashSet<String> = selected_map
        .values()
        .flat_map(|test| {
            test.reasons.iter().filter_map(|r| {
                let changed = slash_path(&r.changed_file);
                let php_helper_self = scope.framework == F::Php
                    && r.via == ["self"]
                    && !changed.ends_with("Test.php");
                (!php_helper_self).then_some(changed)
            })
        })
        .collect();
    traced.extend(extra_traced_changed_files.iter().cloned());
    let supplemental_only = super::unknown_users::supplemental_only(scope);
    let mut triggers = BTreeMap::new();
    let s = scope;
    let [modified, deleted] = changed_and_deleted;
    let files = modified
        .iter()
        .map(|p| (p, false))
        .chain(deleted.iter().map(|p| (p, true)));
    for (changed, removed) in files {
        let rel = slash_path(&super::relative_path(s.root, changed));
        let removed_cs = removed && s.framework == F::Dotnet && rel.ends_with(".cs");
        let direct = removed_cs
            || s.discovered.support.contains(changed)
            || is_native_change(
                s.framework,
                s.root,
                s.config,
                &rel,
                s.sources,
                s.go_module_boundaries,
            );
        let linked = !direct
            && lang::is_linked_language_native_change(
                s.framework,
                s.root,
                s.config,
                changed,
                s.links,
                s.sources,
                s.go_module_boundaries,
            );
        if !direct && !linked {
            continue;
        }
        let unknown = s
            .unknown_users
            .map_or_else(BTreeSet::new, |u| u.reached_by(changed));
        if !unknown.is_empty() || !traced.contains(&rel) || supplemental_only(changed) {
            triggers.insert(changed.clone(), unknown);
        }
    }
    triggers
}

#[path = "scope_deleted.rs"]
mod deleted;
pub(in super::super) use deleted::untraced_deleted_file_warning;
pub(super) use deleted::untraced_deleted_warnings;
pub(in crate::tests) use deleted::UNTRACED_DELETED_FILE_WARNING;
