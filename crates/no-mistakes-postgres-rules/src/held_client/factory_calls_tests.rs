use super::model::{
    ArgExpr, CallSite, CallTarget, ExportBinding, FileId, FileProjection, ImportKind,
    ProjectProjection,
};
use super::options::TransactionHelperSlots;
use super::tests::{test_exp as exp, test_imp};
use rustc_hash::FxHashMap;

fn imp(spec: &str, imported: &str, target: Option<FileId>) -> super::model::ImportBinding {
    test_imp(spec, imported, ImportKind::Named, target)
}

fn file(path: &str, exports: Vec<ExportBinding>) -> FileProjection {
    FileProjection {
        path: path.to_owned(),
        exports,
        ..Default::default()
    }
}

fn site(offset: u32, callee_expr: ArgExpr, target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
        line: 1,
        offset,
        end: offset + 1,
        awaited: false,
        callback_join: false,
        source_callee: "tx".to_owned(),
        callee_expr,
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target,
    }
}

#[test]
fn entry_map_matches_stripped_paths_file_exports_unknown_and_absent_files() {
    let (f_plain, f_dir, f_made, f_barrel, f_star) =
        (FileId(0), FileId(1), FileId(2), FileId(3), FileId(4));
    let (f_ext, f_multi, f_other, f_caller) = (FileId(5), FileId(6), FileId(7), FileId(8));
    let named = [
        ("withPlain", "./plain", "withPlain", Some(f_plain)),
        ("withDir", "./dir", "withDir", Some(f_dir)),
        ("withMade", "./made", "withMade", Some(f_made)),
        ("withBarrel", "./barrel", "withMade", Some(f_barrel)),
        ("withStar", "./star", "withMade", Some(f_star)),
        ("withExt", "./ext", "withExt", Some(f_ext)),
        ("withMulti", "./multi-star", "withMulti", Some(f_multi)),
        ("withOther", "./other", "withMade", Some(f_other)),
        ("withAbsent", "../absent/tx.js", "withAbsent", None),
        (
            "withOtherAbsent",
            "../other-absent/tx.js",
            "withAbsent",
            None,
        ),
        ("withAbs", "/abs/tx", "withAbsent", None),
    ];
    let mut imports: FxHashMap<_, _> = named
        .into_iter()
        .map(|(local, spec, imported, target)| (local.to_owned(), imp(spec, imported, target)))
        .collect();
    imports.insert(
        "withDef".to_owned(),
        test_imp("./made", "default", ImportKind::Default, Some(f_made)),
    );
    imports.insert(
        "madeNs".to_owned(),
        test_imp("./made", "*", ImportKind::Namespace, Some(f_made)),
    );
    let mut project = ProjectProjection {
        files: vec![
            file(
                "src/lib/plain.ts",
                vec![exp("withPlain", "withPlain", None, None)],
            ),
            file(
                "src/lib/dir/index.ts",
                vec![exp("withDir", "withDir", None, None)],
            ),
            file(
                "src/lib/made.ts",
                vec![
                    exp("withMade", "withMade", None, None),
                    exp("default", "default", None, None),
                    exp("relMiss", "x", None, Some("./missing")),
                ],
            ),
            file(
                "src/lib/barrel.ts",
                vec![exp("withMade", "withMade", Some(f_made), Some("./made"))],
            ),
            FileProjection {
                path: "src/lib/star.ts".to_owned(),
                star_reexports: vec![f_made],
                ..Default::default()
            },
            FileProjection {
                path: "src/lib/ext.ts".to_owned(),
                star_packages: vec!["@acme/uninstalled".to_owned()],
                ..Default::default()
            },
            FileProjection {
                path: "src/lib/multi-star.ts".to_owned(),
                star_packages: vec!["@acme/a".to_owned(), "@acme/b".to_owned()],
                ..Default::default()
            },
            file(
                "src/lib/other.ts",
                vec![exp("withMade", "withMade", None, None)],
            ),
            FileProjection {
                path: "src/lib/caller.ts".to_owned(),
                imports,
                ..Default::default()
            },
        ],
    };
    let slot = TransactionHelperSlots {
        callback_argument: 0,
        pool_argument: None,
    };
    let entries = [
        ("src/lib/plain", "withPlain"),
        ("src/lib/dir", "withDir"),
        ("src/lib/made.ts", "withMade"),
        ("src/lib/made.ts", "default"),
        ("src/lib/made.ts", "relMiss"),
        ("src/lib/ext.ts", "withExt"),
        ("src/lib/multi-star.ts", "withMulti"),
        ("src/absent/tx.ts", "withAbsent"),
    ]
    .map(|(m, e)| ((m.to_owned(), e.to_owned()), slot));
    let local = |scope, name: &str| ArgExpr::Local {
        scope,
        name: name.to_owned(),
    };
    let ns = |scope, obj: &str, prop: &str| {
        ArgExpr::Member(Box::new(local(scope, obj)), prop.to_owned())
    };
    let pkg = |spec: &str, exp_p: &str| CallTarget::PackageExport {
        specifier: spec.to_owned(),
        export_path: exp_p.to_owned(),
    };
    project.files[f_caller.0 as usize].call_sites = vec![
        site(1, local(0, "withPlain"), pkg("./plain", "withPlain")),
        site(2, local(0, "withDir"), pkg("./dir", "withDir")),
        site(3, local(0, "withMade"), CallTarget::Unknown),
        site(4, local(0, "withBarrel"), CallTarget::Unknown),
        site(5, local(0, "withStar"), CallTarget::Unknown),
        site(6, local(0, "withDef"), CallTarget::Unknown),
        site(7, ns(0, "madeNs", "withMade"), CallTarget::Unknown),
        site(8, ns(0, "madeNs", "default"), CallTarget::Unknown),
        site(9, local(0, "withExt"), pkg("./ext", "withExt")),
        site(10, local(0, "withMulti"), pkg("./multi-star", "withMulti")),
        site(
            11,
            local(0, "withAbsent"),
            pkg("../absent/tx.js", "withAbsent"),
        ),
        site(12, local(1, "withMade"), CallTarget::Unknown),
        site(13, ns(1, "madeNs", "withMade"), CallTarget::Unknown),
        site(14, ns(0, "withMade", "sub"), CallTarget::Unknown),
        site(15, local(0, "withOther"), CallTarget::Unknown),
        site(
            16,
            local(0, "withOtherAbsent"),
            pkg("../other-absent/tx.js", "withAbsent"),
        ),
        site(17, local(0, "withAbs"), pkg("/abs/tx", "withAbsent")),
        site(18, ArgExpr::Unknown, CallTarget::Unknown),
    ];
    let calls = super::factory_calls::EntryCalls::from_entries(&project, entries);
    for hit in 1..=11 {
        assert!(calls.matches(f_caller, (hit, hit + 1), |_| true), "{hit}");
    }
    for miss in 12..=18 {
        assert!(
            !calls.matches(f_caller, (miss, miss + 1), |_| true),
            "{miss}"
        );
    }
    assert!(!calls.matches(f_caller, (99, 100), |_| true));
}
