use super::{after_miss, apply, note_dropped, Choice, Gate};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::ts_resolver::{
    normalize_path, ImportResolver, TsConfig, VisiblePathLookup,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::{
    PathProvenance, RouteKind, RouteSite,
};
use no_mistakes_core::codebase::ts_source::module_facts::{
    ModuleDiagnostic, ModuleImport, ModuleImportBinding, ModuleSpan, TypeScriptModuleFacts,
};
use no_mistakes_core::codebase::workspace_resolution::{IndexedWorkspaceMap, WorkspacePackage};
use no_mistakes_core::fx::PathSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn a_readable_relative_is_followed_when_classify_misses() {
    let config = TsConfig::default();
    let workspace = IndexedWorkspaceMap::default();
    let visible = PathSet::default();
    let resolver = ImportResolver::new(&config);
    let gate = Gate {
        resolver: &resolver,
        workspace: &workspace,
        visible: &visible,
        resolver_name: "private",
        selection: None,
    };
    let importer = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(matches!(
        after_miss(&gate, &importer, "./Cargo.toml", ImportKind::Static, false),
        Choice::Follow(_)
    ));
    assert!(matches!(
        after_miss(
            &gate,
            &importer,
            "./no-such-scan-target.mts",
            ImportKind::Static,
            false
        ),
        Choice::Unread(reason) if reason.contains("did not resolve")
    ));
    assert!(matches!(
        after_miss(&gate, &importer, "@scope/missing", ImportKind::Static, true),
        Choice::Unread(reason) if reason.contains("workspace")
    ));
}

#[test]
fn apply_follows_a_readable_file_and_names_a_missing_specifier() {
    let config = TsConfig::default();
    let workspace = IndexedWorkspaceMap::default();
    let visible = PathSet::default();
    let resolver = ImportResolver::new(&config);
    let gate = Gate {
        resolver: &resolver,
        workspace: &workspace,
        visible: &visible,
        resolver_name: "private",
        selection: None,
    };
    let importer = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let mut provenance = PathProvenance::default();
    provenance.unsafe_modules.insert("./Cargo.toml".to_string());
    provenance
        .unsafe_modules
        .insert("./no-such-scan-target.mts".to_string());
    let facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts::default()));
        __f
    };
    let mut consumed = super::super::Consumed::default();
    apply(&gate, &mut consumed, &importer, &facts, &provenance);
    assert!(consumed.contains(&importer));
    assert_eq!(consumed.unknown_sites().len(), 1);
}

#[test]
fn dropped_path_facts_do_not_record_an_unread_module() {
    let mut consumed = super::super::Consumed::default();
    let facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts::default()));
        __f
    };
    let file = Path::new("/repo/src/fn.mts");
    note_dropped(&mut consumed, file, &facts);
    assert!(consumed.contains(file));
    assert!(consumed.unknown_sites().is_empty());
}

#[test]
fn a_recognized_package_entry_is_followed_when_the_file_exists() {
    let cargo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let workspace = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@scope/pkg".to_string(),
        dir: PathBuf::from("/repo/packages/pkg"),
        entry: Some(cargo.clone()),
        exports: None,
        imports: None,
    }]);
    let config = TsConfig::default();
    let resolver = ImportResolver::new(&config);
    let visible = PathSet::default();
    let gate = Gate {
        resolver: &resolver,
        workspace: &workspace,
        visible: &visible,
        resolver_name: "private",
        selection: None,
    };
    assert!(matches!(
        after_miss(&gate, &cargo, "@scope/pkg", ImportKind::Static, true),
        Choice::Follow(path) if path == cargo
    ));
}

#[test]
fn dropped_reasons_name_missing_facts_and_diagnostics() {
    assert_eq!(
        super::dropped_reason(&TsFileFacts::default()),
        "path facts were dropped"
    );
    let empty = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts::default()));
        __f
    };
    assert_eq!(super::dropped_reason(&empty), "path facts were dropped");
    let diagnosed = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts {
            diagnostics: vec![
                ModuleDiagnostic {
                    kind: "unsupported".to_string(),
                    message: "Non-literal or unsupported require specifier".to_string(),
                    span: None,
                },
                ModuleDiagnostic {
                    kind: "unsupported".to_string(),
                    message: "Shadowed require is not a module loader".to_string(),
                    span: None,
                },
            ],
            ..TypeScriptModuleFacts::default()
        }));
        __f
    };
    assert_eq!(
        super::dropped_reason(&diagnosed),
        "Non-literal or unsupported require specifier; Shadowed require is not a module loader"
    );
}

#[test]
fn files_on_disk_sees_a_real_file_and_an_empty_visible_set() {
    let disk = super::FilesOnDisk;
    let cargo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(disk.contains_visible(&cargo));
    assert!(!disk.contains_visible(Path::new("/no/such/scan-resolve-target.mts")));
    assert_eq!(disk.visible_len(), 0);
    assert!(disk.visible_cache_key().is_empty());
}

#[test]
fn dropped_path_facts_trace_when_resolve_debug_is_set() {
    let previous = std::env::var_os("NO_MISTAKES_SCAN_RESOLVE_DEBUG");
    std::env::set_var("NO_MISTAKES_SCAN_RESOLVE_DEBUG", "1");
    let mut consumed = super::super::Consumed::default();
    let facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts::default()));
        __f
    };
    let file = Path::new("/repo/src/fn.mts");
    note_dropped(&mut consumed, file, &facts);
    match previous {
        Some(value) => std::env::set_var("NO_MISTAKES_SCAN_RESOLVE_DEBUG", value),
        None => std::env::remove_var("NO_MISTAKES_SCAN_RESOLVE_DEBUG"),
    }
    assert!(consumed.contains(file));
    assert!(consumed.unknown_sites().is_empty());
}

fn dual_export_workspace() -> (PathBuf, PathBuf, PathBuf, IndexedWorkspaceMap) {
    let fixture_root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/test-no-live-repository-scan/dual-export-require/both-import-and-require",
    ));
    let pkg_dir = fixture_root.join("packages/scanner");
    let esm = pkg_dir.join("esm.mts");
    let cjs = pkg_dir.join("cjs.cts");
    let consumer = fixture_root.join("packages/app/src/consumer.mts");
    let workspace = IndexedWorkspaceMap::from_packages(vec![WorkspacePackage {
        name: "@fixture/scanner".to_string(),
        dir: pkg_dir,
        entry: Some(esm.clone()),
        exports: Some(serde_json::json!({
            ".": {
                "import": "./esm.mts",
                "require": "./cjs.cts"
            }
        })),
        imports: None,
    }]);
    (consumer, esm, cjs, workspace)
}

#[test]
fn after_miss_and_apply_resolve_require_and_mixed_routes_by_load_kind() {
    let (consumer, esm, cjs, workspace) = dual_export_workspace();
    let config = TsConfig::default();
    let resolver = ImportResolver::new(&config);
    let visible = PathSet::from_iter([consumer.clone(), esm.clone(), cjs.clone()]);
    let gate = Gate {
        resolver: &resolver,
        workspace: &workspace,
        visible: &visible,
        resolver_name: "private",
        selection: None,
    };
    assert!(matches!(
        after_miss(&gate, &consumer, "@fixture/scanner", ImportKind::Static, true),
        Choice::Follow(path) if path == esm
    ));
    assert!(matches!(
        after_miss(&gate, &consumer, "@fixture/scanner", ImportKind::Require, true),
        Choice::Follow(path) if path == cjs
    ));

    let facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts::default()));
        __f
    };
    let mut require_only = PathProvenance::default();
    require_only
        .unsafe_modules
        .insert("@fixture/scanner".to_string());
    require_only.route_sites.push(RouteSite {
        start: 0,
        line: 1,
        kind: RouteKind::Require,
        detail: "@fixture/scanner".to_string(),
    });
    let mut consumption = super::super::Consumed::default();
    apply(&gate, &mut consumption, &consumer, &facts, &require_only);
    assert!(consumption.contains(&cjs));
    assert!(!consumption.contains(&esm));

    let mut mixed = PathProvenance::default();
    mixed.unsafe_modules.insert("@fixture/scanner".to_string());
    mixed.route_sites.push(RouteSite {
        start: 0,
        line: 1,
        kind: RouteKind::Namespace,
        detail: "@fixture/scanner".to_string(),
    });
    mixed.route_sites.push(RouteSite {
        start: 40,
        line: 2,
        kind: RouteKind::Require,
        detail: "@fixture/scanner".to_string(),
    });
    let mut both_consumed = super::super::Consumed::default();
    apply(&gate, &mut both_consumed, &consumer, &facts, &mixed);
    assert!(both_consumed.contains(&esm));
    assert!(both_consumed.contains(&cjs));

    let mut vi_import = PathProvenance::default();
    vi_import
        .unsafe_modules
        .insert("@fixture/scanner".to_string());
    vi_import.route_sites.push(RouteSite {
        start: 0,
        line: 1,
        kind: RouteKind::ViImport,
        detail: "@fixture/scanner".to_string(),
    });
    let mut vi_consumed = super::super::Consumed::default();
    apply(&gate, &mut vi_consumed, &consumer, &facts, &vi_import);
    assert!(vi_consumed.contains(&esm));
    assert!(!vi_consumed.contains(&cjs));

    let span = ModuleSpan { start: 0, end: 0 };
    let escaped_facts = {
        let mut __f = TsFileFacts::default();
        __f.module_bindings = Some(Arc::new(TypeScriptModuleFacts {
            imports: vec![ModuleImport {
                specifier: "@fixture/scanner".to_string(),
                type_only: false,
                span,
                bindings: vec![ModuleImportBinding {
                    imported: "scanImpl".to_string(),
                    local: "scanImpl".to_string(),
                    kind: "named".to_string(),
                    type_only: false,
                    binding_id: 0,
                    span,
                    namespace_members: None,
                    namespace_calls: Vec::new(),
                    namespace_type_members: Vec::new(),
                }],
                qualifier: None,
                picked: None,
                is_type_reference: false,
            }],
            ..TypeScriptModuleFacts::default()
        }));
        __f
    };
    let mut escaped_mixed = PathProvenance::default();
    escaped_mixed
        .unsafe_modules
        .insert("@fixture/scanner".to_string());
    escaped_mixed.value_refs.insert("scanImpl".to_string());
    escaped_mixed.route_sites.push(RouteSite {
        start: 40,
        line: 3,
        kind: RouteKind::Require,
        detail: "@fixture/scanner".to_string(),
    });
    let mut escaped_consumed = super::super::Consumed::default();
    apply(
        &gate,
        &mut escaped_consumed,
        &consumer,
        &escaped_facts,
        &escaped_mixed,
    );
    assert!(escaped_consumed.contains(&esm));
    assert!(escaped_consumed.contains(&cjs));
}

#[test]
fn specifier_line_for_kind_prefers_matching_route_kind_and_falls_back() {
    let mut provenance = PathProvenance::default();
    provenance
        .import_lines
        .insert("@fixture/scanner".to_string(), 1);
    provenance.route_sites.push(RouteSite {
        start: 0,
        line: 1,
        kind: RouteKind::Namespace,
        detail: "@fixture/scanner".to_string(),
    });
    provenance.route_sites.push(RouteSite {
        start: 40,
        line: 2,
        kind: RouteKind::Require,
        detail: "@fixture/scanner".to_string(),
    });
    assert_eq!(
        super::super::super::route_index::specifier_line_for_kind(
            &provenance,
            &[],
            "",
            "@fixture/scanner",
            ImportKind::Require,
        ),
        2
    );
    assert_eq!(
        super::super::super::route_index::specifier_line_for_kind(
            &PathProvenance::default(),
            &[],
            "",
            "@fixture/scanner",
            ImportKind::Require,
        ),
        1
    );
}
