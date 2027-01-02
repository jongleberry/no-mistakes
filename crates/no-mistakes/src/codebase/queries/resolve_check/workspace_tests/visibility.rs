use super::super::classification::classify;
use super::super::tests::named_fixture;
use super::super::{Importer, Status};
use crate::codebase::ts_resolver::ImportResolver;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

#[test]
fn workspace_target_outside_prepared_visibility_is_unresolved() {
    let root = named_fixture("workspace-resolve-check");
    let target = super::super::super::shared::resolve_target(
        Path::new("packages/app/valid.mts"),
        Some(&root),
        None,
    )
    .unwrap();
    let mut visible = target.visible_files().clone();
    visible.remove(&RepoPath::resolve_os_path(&root, "packages/lib/target.mts"));
    let resolver =
        ImportResolver::new_in_session(target.tsconfig().unwrap(), Some(&visible), &target.session);
    let facts = super::super::super::reverse::collect_target_import_facts(
        &target,
        std::slice::from_ref(&target),
    );
    let file_facts = &facts[&target.abs_file];
    let (index, import) = file_facts
        .imports
        .iter()
        .enumerate()
        .find(|(_, imp)| imp.specifier == "@fx/lib/target")
        .unwrap();
    let ambient = super::super::classification::AmbientModulesCache::default();
    let declared_outputs = crate::codebase::generated_sources::DeclaredOutputs::default();
    let (row, warnings) = classify(
        import,
        index,
        &import.specifier,
        Importer {
            emit: &Default::default(),
            role_emit: &Default::default(),
            root_dirs: &[],
            file: &target.abs_file,
            tsconfig_path: None,
            root: &root,
            facts: file_facts,
            sources: &target.sources,
            ambient: &ambient,
            declared_outputs: &declared_outputs,
        },
        &resolver,
        &target.session.workspace(&root),
        &visible,
    );
    assert!(warnings.is_empty());
    assert!(row.status == Status::Unresolved);
    assert!(row.resolved.is_none());
}
