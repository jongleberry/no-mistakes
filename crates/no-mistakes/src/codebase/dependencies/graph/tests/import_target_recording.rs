use super::super::{
    import_target_for, merge_import_target_for_kind, GraphFiles, ImportTarget, PathInterner,
};
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn path(text: &str) -> PathBuf {
    PathBuf::from(text)
}

fn tsconfig(paths: Vec<(String, Vec<String>)>) -> TsConfig {
    let root = path("/repo");
    TsConfig {
        dir: root.clone(),
        paths,
        paths_dir: root,
        base_url: None,
    }
}

fn workspace(entry: &Path) -> crate::codebase::workspaces::IndexedWorkspaceMap {
    crate::codebase::workspaces::IndexedWorkspaceMap::from_packages(vec![
        crate::codebase::workspaces::WorkspacePackage {
            name: "@widgets/orders".to_string(),
            dir: path("/repo/orders"),
            entry: Some(entry.to_path_buf()),
            exports: None,
            imports: None,
        },
    ])
}

fn recorded(
    specifier: &str,
    importer: &Path,
    resolver: &ImportResolver<'_>,
    workspace: &crate::codebase::workspaces::IndexedWorkspaceMap,
    files: &GraphFiles,
) -> ImportTarget<PathBuf> {
    let classification =
        resolver.classify_import(specifier, importer, workspace, files, ImportKind::Static);
    let target = classification
        .resolver_path()
        .and_then(|target| files.visible_path(target));
    let interner = PathInterner::new();
    match import_target_for(
        target,
        &classification,
        resolver,
        importer,
        specifier,
        workspace,
        files,
        &interner,
    ) {
        ImportTarget::File(p) => ImportTarget::File(p.to_path_buf()),
        ImportTarget::External => ImportTarget::External,
        ImportTarget::Unresolved => ImportTarget::Unresolved,
        ImportTarget::Ambiguous => ImportTarget::Ambiguous,
    }
}

#[test]
fn workspace_files_are_recorded_and_packages_are_external() {
    let importer = path("/repo/widgets/list.ts");
    let entry = path("/repo/orders/index.ts");
    let files = GraphFiles::from_files(vec![importer.clone(), entry.clone()]);
    let packages = workspace(&entry);
    let config = tsconfig(Vec::new());
    let resolver = ImportResolver::new(&config);
    assert_eq!(
        recorded("@widgets/orders", &importer, &resolver, &packages, &files),
        ImportTarget::File(entry)
    );
    assert_eq!(
        recorded("node:fs", &importer, &resolver, &packages, &files),
        ImportTarget::External
    );
    assert_eq!(
        recorded("orders-widget", &importer, &resolver, &packages, &files),
        ImportTarget::External
    );
    assert_eq!(
        recorded("./missing-widget", &importer, &resolver, &packages, &files),
        ImportTarget::Unresolved
    );

    let alias_config = tsconfig(vec![(
        "@widgets/*".to_string(),
        vec!["./widgets/*".to_string()],
    )]);
    let aliased = ImportResolver::new(&alias_config);
    assert_eq!(
        recorded(
            "@widgets/missing-item",
            &importer,
            &aliased,
            &packages,
            &files
        ),
        ImportTarget::Unresolved
    );
}

#[test]
fn missing_absolute_paths_stay_unresolved() {
    let importer = path("/repo/widgets/list.ts");
    let entry = path("/repo/orders/index.ts");
    let files = GraphFiles::from_files(vec![importer.clone(), entry.clone()]);
    let packages = workspace(&entry);
    let config = tsconfig(Vec::new());
    let resolver = ImportResolver::new(&config);
    for specifier in [
        "C:/repo/widgets/missing.ts",
        "C:\\repo\\widgets\\missing.ts",
        "\\\\repo\\widgets\\missing.ts",
    ] {
        assert_eq!(
            recorded(specifier, &importer, &resolver, &packages, &files),
            ImportTarget::Unresolved,
            "{specifier}"
        );
    }
    for specifier in ["C:missing", "C:"] {
        assert_eq!(
            recorded(specifier, &importer, &resolver, &packages, &files),
            ImportTarget::External,
            "{specifier}"
        );
    }
}

#[test]
fn one_specifier_can_keep_distinct_import_and_require_targets() {
    let importer = path("/repo/widgets/both.cjs");
    let esm = path("/repo/orders/esm.mjs");
    let cjs = path("/repo/orders/cjs.cjs");
    let mut targets = super::super::ImportTargetMap::default();
    merge_import_target_for_kind(
        &mut targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Dynamic,
        ImportTarget::File(Arc::from(esm.as_path())),
        true,
    );
    merge_import_target_for_kind(
        &mut targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Require,
        ImportTarget::File(Arc::from(cjs.as_path())),
        true,
    );

    let records = targets.get(importer.as_path()).expect("importer targets");
    assert_eq!(
        records.get_for_kind("@widgets/orders", ImportKind::Dynamic),
        Some(&ImportTarget::File(Arc::from(esm.as_path())))
    );
    assert_eq!(
        records.get_for_kind("@widgets/orders", ImportKind::Require),
        Some(&ImportTarget::File(Arc::from(cjs.as_path())))
    );
    assert_eq!(
        records.get("@widgets/orders"),
        Some(&ImportTarget::Ambiguous)
    );
}

#[test]
fn kind_specific_file_lookup_ignores_aggregate_ambiguity() {
    let importer = path("/repo/widgets/both.ts");
    let runtime = path("/repo/orders/runtime.ts");
    let types = path("/repo/orders/types.d.ts");
    let mut graph = crate::codebase::dependencies::graph::test_support::from_raw_maps(
        path("/repo"),
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    );
    merge_import_target_for_kind(
        &mut graph.import_targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Static,
        ImportTarget::File(Arc::from(runtime.as_path())),
        true,
    );
    merge_import_target_for_kind(
        &mut graph.import_targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Type,
        ImportTarget::File(Arc::from(types.as_path())),
        true,
    );
    merge_import_target_for_kind(
        &mut graph.import_targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Dynamic,
        ImportTarget::External,
        true,
    );

    assert_eq!(
        graph.resolved_import_file(&importer, "@widgets/orders"),
        None
    );
    assert_eq!(
        graph.resolved_import_file_for_kind(&importer, "@widgets/orders", ImportKind::Static),
        Some(runtime.as_path())
    );
    assert_eq!(
        graph.resolved_import_file_for_kind(&importer, "@widgets/orders", ImportKind::Type),
        Some(types.as_path())
    );
    assert_eq!(
        graph.resolved_import_file_for_kind(&importer, "@widgets/orders", ImportKind::Dynamic),
        None
    );
}

#[test]
fn synthetic_mixed_type_operations_do_not_change_the_syntactic_aggregate() {
    let importer = path("/repo/widgets/mixed.ts");
    let runtime = path("/repo/orders/runtime.ts");
    let types = path("/repo/orders/types.d.ts");
    let mut graph = crate::codebase::dependencies::graph::test_support::from_raw_maps(
        path("/repo"),
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    );
    merge_import_target_for_kind(
        &mut graph.import_targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Static,
        ImportTarget::File(Arc::from(runtime.as_path())),
        true,
    );
    merge_import_target_for_kind(
        &mut graph.import_targets,
        Arc::from(importer.as_path()),
        Arc::from("@widgets/orders"),
        ImportKind::Type,
        ImportTarget::File(Arc::from(types.as_path())),
        false,
    );

    assert_eq!(
        graph.resolved_import_file(&importer, "@widgets/orders"),
        Some(runtime.as_path())
    );
    assert_eq!(
        graph.resolved_import_file_for_kind(&importer, "@widgets/orders", ImportKind::Type),
        Some(types.as_path())
    );
}

#[test]
fn specifier_import_targets_same_kind_differing_aggregate_transitions_cleanly() {
    let importer: Arc<Path> = Arc::from(Path::new("/repo/a.ts"));
    let first: Arc<Path> = Arc::from(Path::new("/repo/first.ts"));
    let second: Arc<Path> = Arc::from(Path::new("/repo/second.ts"));
    let spec: Arc<str> = Arc::from("./dep");

    let mut false_then_true = super::super::ImportTargetMap::default();
    merge_import_target_for_kind(
        &mut false_then_true,
        Arc::clone(&importer),
        Arc::clone(&spec),
        ImportKind::Static,
        ImportTarget::File(Arc::clone(&first)),
        false,
    );
    assert_eq!(false_then_true[&importer].get(&spec), None);
    merge_import_target_for_kind(
        &mut false_then_true,
        Arc::clone(&importer),
        Arc::clone(&spec),
        ImportKind::Static,
        ImportTarget::File(Arc::clone(&second)),
        true,
    );
    assert_eq!(
        false_then_true[&importer].get(&spec),
        Some(&ImportTarget::File(Arc::clone(&second)))
    );
    assert_eq!(
        false_then_true[&importer].get_for_kind(&spec, ImportKind::Static),
        Some(&ImportTarget::Ambiguous)
    );

    let mut true_then_false = super::super::ImportTargetMap::default();
    merge_import_target_for_kind(
        &mut true_then_false,
        Arc::clone(&importer),
        Arc::clone(&spec),
        ImportKind::Static,
        ImportTarget::File(Arc::clone(&first)),
        true,
    );
    merge_import_target_for_kind(
        &mut true_then_false,
        Arc::clone(&importer),
        Arc::clone(&spec),
        ImportKind::Static,
        ImportTarget::File(Arc::clone(&second)),
        false,
    );
    assert_eq!(
        true_then_false[&importer].get(&spec),
        Some(&ImportTarget::File(Arc::clone(&first)))
    );
    assert_eq!(
        true_then_false[&importer].get_for_kind(&spec, ImportKind::Static),
        Some(&ImportTarget::Ambiguous)
    );
}
