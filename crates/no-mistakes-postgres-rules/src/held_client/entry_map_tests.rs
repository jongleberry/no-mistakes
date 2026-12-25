use super::entry_map::{EntryMap, PathIndex};
use super::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, ExportBinding, FileId, FileProjection, ImportKind,
    ProjectProjection,
};
use super::tests::{test_exp as exp, test_imp};
use rustc_hash::FxHashMap;

fn site(target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
        line: 1,
        offset: 1,
        end: 2,
        awaited: false,
        callback_join: false,
        source_callee: "withTx".to_owned(),
        callee_expr: ArgExpr::Unknown,
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target,
    }
}

#[test]
fn concrete_star_export_beats_external_star_type_only_and_unresolved_siblings() {
    let (f_tx, f_types, f_type_only, f_rel_miss, f_barrel, f_star_a, f_star_b, f_ambig, f_caller) = (
        FileId(0),
        FileId(1),
        FileId(2),
        FileId(3),
        FileId(4),
        FileId(5),
        FileId(6),
        FileId(7),
        FileId(8),
    );
    let mut caller_imports = FxHashMap::default();
    caller_imports.insert(
        "withTx".to_owned(),
        test_imp("./db/tx", "withTx", ImportKind::Named, Some(f_tx)),
    );
    caller_imports.insert(
        "ambig".to_owned(),
        test_imp("./ambig", "withTx", ImportKind::Named, Some(f_ambig)),
    );
    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/db/tx.ts".to_owned(),
                module_callables: FxHashMap::from_iter([("withTx".to_owned(), 42)]),
                exports: vec![exp("withTx", "withTx", None, None)],
                ..Default::default()
            },
            FileProjection {
                path: "src/db/types.ts".to_owned(),
                star_packages: vec!["zod".to_owned()],
                ..Default::default()
            },
            FileProjection {
                path: "src/db/type-only.ts".to_owned(),
                exports: vec![ExportBinding {
                    exported: "withTx".to_owned(),
                    local: "withTx".to_owned(),
                    reexport_file: None,
                    reexport_specifier: None,
                    is_type_only: true,
                }],
                ..Default::default()
            },
            FileProjection {
                path: "src/db/rel-miss.ts".to_owned(),
                exports: vec![exp("withTx", "withTx", None, Some("./missing"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/db/index.ts".to_owned(),
                star_reexports: vec![f_tx, f_types, f_type_only, f_rel_miss],
                ..Default::default()
            },
            FileProjection {
                path: "src/star-a.ts".to_owned(),
                star_packages: vec!["@a/pkg".to_owned()],
                ..Default::default()
            },
            FileProjection {
                path: "src/star-b.ts".to_owned(),
                star_packages: vec!["@b/pkg".to_owned()],
                ..Default::default()
            },
            FileProjection {
                path: "src/ambig.ts".to_owned(),
                star_reexports: vec![f_star_a, f_star_b],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                imports: caller_imports,
                ..Default::default()
            },
        ],
    };
    let paths = PathIndex::build(&project);
    let entries =
        FxHashMap::from_iter([(("src/db/index.ts".to_owned(), "withTx".to_owned()), 1u8)]);
    let map = EntryMap::build(&project, &paths, &entries);
    let key = CallableKey {
        file: f_tx,
        callable_id: 42,
    };
    assert_eq!(map.definition_value(key), Some(&1));
    assert_eq!(
        map.resolve(
            &project,
            f_caller,
            &site(CallTarget::RepoCallable {
                callee: key,
                specifier: Some("./db/tx".to_owned()),
                export_path: Some("withTx".to_owned()),
                target_export: Some("withTx".to_owned()),
            })
        ),
        Some(&1)
    );
    let ambig_entries =
        FxHashMap::from_iter([(("src/ambig.ts".to_owned(), "withTx".to_owned()), 1u8)]);
    let ambig_map = EntryMap::build(&project, &paths, &ambig_entries);
    let mut visited = rustc_hash::FxHashSet::default();
    assert_eq!(
        super::helpers::resolve_repo_export(&project, f_ambig, "withTx", &mut visited),
        None
    );
    assert_eq!(
        ambig_map.resolve(
            &project,
            f_caller,
            &site(CallTarget::PackageExport {
                specifier: "./ambig".to_owned(),
                export_path: "withTx".to_owned(),
            })
        ),
        Some(&1)
    );
    let _ = f_barrel;
}

#[test]
fn non_relative_entry_colliding_with_root_file_still_matches_as_package() {
    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "postgres.ts".to_owned(),
                exports: vec![exp("unrelated", "unrelated", None, None)],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                ..Default::default()
            },
        ],
    };
    let paths = PathIndex::build(&project);
    let entries = FxHashMap::from_iter([(("postgres".to_owned(), "withTx".to_owned()), 7u8)]);
    let map = EntryMap::build(&project, &paths, &entries);
    let hit = map.resolve(
        &project,
        FileId(1),
        &site(CallTarget::PackageExport {
            specifier: "postgres".to_owned(),
            export_path: "withTx".to_owned(),
        }),
    );
    assert_eq!(hit, Some(&7));
}
