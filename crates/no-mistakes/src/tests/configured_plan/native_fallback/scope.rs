use super::super::native_fallback_lang as lang;
use super::{
    dotnet, dotnet_fallback_tests, slash_path, swift_manifest_fallback_tests, NativeFallbackScope,
    NoMistakesConfig, Path, PathBuf, TestFramework as F,
};
use crate::tests::prepared_plan::revisions::RevisionSources;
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

pub(super) fn is_scoped_native_change(scope: NativeFallbackScope<'_>, rel: &str) -> bool {
    is_native_change(
        scope.framework,
        scope.root,
        scope.config,
        rel,
        scope.sources,
        scope.revisions,
    )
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

fn is_native_change(
    framework: F,
    root: &Path,
    config: &NoMistakesConfig,
    rel: &str,
    sources: &SourceStore,
    revisions: Option<&RevisionSources>,
) -> bool {
    let rel = slash_path(rel);
    match framework {
        F::Dotnet => {
            rel.ends_with(".csproj")
                || dotnet::is_configured_solution(root, config, &rel)
                || is_dotnet_global_configuration(&rel)
                || (rel.ends_with(".cs") && !dotnet::is_test_path(&rel))
        }
        F::Swift => {
            rel.rsplit('/')
                .next()
                .is_some_and(no_mistakes::codebase::swift::is_swift_manifest_name)
                || no_mistakes::codebase::swift::is_xcode_manifest_path(Path::new(&rel))
                || (rel.ends_with(".swift")
                    && !rel
                        .split('/')
                        .any(|part| part.eq_ignore_ascii_case("tests")))
        }
        F::Playwright | F::Vitest | F::Jest | F::Bun | F::Node => false,
        _ => lang::is_language_native_change_with_revisions(
            framework, root, config, &rel, sources, revisions,
        ),
    }
}

fn is_dotnet_global_configuration(rel: &str) -> bool {
    matches!(
        rel.rsplit('/').next(),
        Some("Directory.Build.props" | "Directory.Build.targets" | "NuGet.config" | "global.json")
    )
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
    let [modified, deleted] = changed_and_deleted;
    let modified = modified.iter().map(|p| (p, false));
    for (changed, removed) in modified.chain(deleted.iter().map(|p| (p, true))) {
        let rel = slash_path(&super::relative_path(scope.root, changed));
        // A deleted test helper is no longer present in discovery's support set.
        let removed_cs = removed && scope.framework == F::Dotnet && rel.ends_with(".cs");
        if !removed_cs
            && !scope.discovered.support.contains(changed)
            && !is_scoped_native_change(scope, &rel)
            && !lang::is_linked_language_native_change(
                scope.framework,
                scope.root,
                scope.config,
                changed,
                scope.links,
                scope.sources,
                scope.revisions,
            )
        {
            continue;
        }
        let unknown = scope
            .unknown_users
            .map_or_else(BTreeSet::new, |u| u.reached_by(changed));
        if !unknown.is_empty() || !traced.contains(&rel) || supplemental_only(changed) {
            triggers.insert(changed.clone(), unknown);
        }
    }
    triggers
}

pub(in crate::tests) const UNTRACED_DELETED_FILE_WARNING: &str = "untraced-deleted-file";

pub(in super::super) fn untraced_deleted_file_warning(
    framework: F,
    root: &Path,
    path: &Path,
) -> crate::tests::Warning {
    let name = super::framework_name(framework);
    let file = super::relative_path(root, path);
    crate::tests::Warning {
        r#type: UNTRACED_DELETED_FILE_WARNING.to_string(),
        message: format!("File `{file}` was deleted; {name} users of it could not be determined."),
        file,
        line: None,
    }
}

pub(super) fn untraced_deleted_warnings(
    framework: F,
    root: &Path,
    untraced: &BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    deleted_files: &[PathBuf],
) -> Vec<crate::tests::Warning> {
    if deleted_files.is_empty() {
        return Vec::new();
    }
    let deleted: HashSet<&Path> = deleted_files.iter().map(PathBuf::as_path).collect();
    untraced
        .keys()
        .filter(|path| deleted.contains(path.as_path()))
        .map(|path| untraced_deleted_file_warning(framework, root, path))
        .collect()
}
