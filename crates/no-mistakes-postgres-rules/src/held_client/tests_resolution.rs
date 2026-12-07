use super::helpers::HelperResolver;
use super::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, ExportBinding, FileId, FileProjection,
    ImportBinding, ImportKind, LocalAlias, ProjectProjection,
};
use super::options::{compile_options, Options, TransactionHelperOption};
use super::pool_ctor::resolves_to_pool_ctor;
use rustc_hash::FxHashMap;

fn exp(
    exported: &str,
    local: &str,
    reexport_file: Option<FileId>,
    spec: Option<&str>,
) -> ExportBinding {
    ExportBinding {
        exported: exported.to_owned(),
        local: local.to_owned(),
        reexport_file,
        reexport_specifier: spec.map(str::to_owned),
    }
}

fn imp(spec: &str, imported: &str, kind: ImportKind, target_file: Option<FileId>) -> ImportBinding {
    ImportBinding {
        specifier: spec.to_owned(),
        imported: imported.to_owned(),
        kind,
        target_file,
    }
}

fn dummy_site(target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
        line: 1,
        offset: 1,
        source_callee: "tx".to_owned(),
        callee_expr: ArgExpr::Unknown,
        arguments: vec![],
        spread_at: None,
        target,
    }
}

#[test]
fn pool_ctor_follows_reexports_imports_and_stops_on_cycles() {
    let f_direct_reexp = FileId(0);
    let f_hop_reexp = FileId(1);
    let f_imp_reexp = FileId(2);
    let f_imp_hop = FileId(3);
    let f_cycle_a = FileId(4);
    let f_cycle_b = FileId(5);
    let f_dead = FileId(6);

    let mut imp_reexp_imports = FxHashMap::default();
    imp_reexp_imports.insert(
        "PgPool".to_owned(),
        imp("pg", "Pool", ImportKind::Named, None),
    );
    let mut imp_hop_imports = FxHashMap::default();
    imp_hop_imports.insert(
        "MyPool".to_owned(),
        imp("./imp_reexp", "Pool", ImportKind::Named, Some(f_imp_reexp)),
    );

    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/direct_reexp.ts".to_owned(),
                exports: vec![
                    exp("Pool", "Pool", None, Some("pg")),
                    exp("Bad", "Bad", None, Some("./missing")),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/hop_reexp.ts".to_owned(),
                exports: vec![exp(
                    "Pool",
                    "Pool",
                    Some(f_direct_reexp),
                    Some("./direct_reexp"),
                )],
                ..Default::default()
            },
            FileProjection {
                path: "src/imp_reexp.ts".to_owned(),
                imports: imp_reexp_imports,
                exports: vec![
                    exp("Pool", "PgPool", None, None),
                    exp("LocalOnly", "unimported", None, None),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/imp_hop.ts".to_owned(),
                imports: imp_hop_imports,
                exports: vec![exp("Pool", "MyPool", None, None)],
                ..Default::default()
            },
            FileProjection {
                path: "src/cycle_a.ts".to_owned(),
                exports: vec![exp("Pool", "Pool", Some(f_cycle_b), Some("./cycle_b"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/cycle_b.ts".to_owned(),
                exports: vec![exp("Pool", "Pool", Some(f_cycle_a), Some("./cycle_a"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/dead.ts".to_owned(),
                ..Default::default()
            },
        ],
    };
    let opts = compile_options(&Options::default()).unwrap();

    assert!(resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "pg",
        "default.Pool",
        None
    ));
    assert!(!resolves_to_pool_ctor(
        &project, &opts, f_dead, "other", "Pool", None
    ));
    assert!(resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "./hop",
        "Pool",
        Some(f_hop_reexp)
    ));
    assert!(resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "./imp_hop",
        "Pool",
        Some(f_imp_hop)
    ));
    assert!(!resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "./cycle",
        "Pool",
        Some(f_cycle_a)
    ));
    assert!(!resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "./direct",
        "Bad",
        Some(f_direct_reexp)
    ));
    assert!(!resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "./imp",
        "LocalOnly",
        Some(f_imp_reexp)
    ));
    assert!(!resolves_to_pool_ctor(
        &project,
        &opts,
        f_dead,
        "./dead",
        "Missing",
        Some(f_dead)
    ));
}

#[test]
fn helper_resolver_handles_reexports_stars_packages_aliases_and_cycles() {
    let f_impl = FileId(0);
    let f_barrel = FileId(1);
    let f_pkg_wrap = FileId(2);
    let f_other = FileId(5);
    let f_cycle = FileId(6);
    let f_caller = FileId(7);

    let mut impl_callables = FxHashMap::default();
    impl_callables.insert("runTx".to_owned(), 10);
    let mut impl_imports = FxHashMap::default();
    impl_imports.insert(
        "pkgTx".to_owned(),
        imp("@acme/tx", "withTx", ImportKind::Named, None),
    );
    impl_imports.insert(
        "relMiss".to_owned(),
        imp("./missing", "x", ImportKind::Named, None),
    );
    impl_imports.insert(
        "hopTx".to_owned(),
        imp("./other", "otherTx", ImportKind::Named, Some(f_other)),
    );

    let mut other_callables = FxHashMap::default();
    other_callables.insert("otherTx".to_owned(), 20);

    let mut caller_imports = FxHashMap::default();
    caller_imports.insert(
        "barrelTx".to_owned(),
        imp("./barrel", "tx", ImportKind::Named, Some(f_barrel)),
    );
    caller_imports.insert(
        "pkgWrap".to_owned(),
        imp("./pkg_wrap", "wrap", ImportKind::Named, Some(f_pkg_wrap)),
    );

    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/impl.ts".to_owned(),
                module_callables: impl_callables,
                imports: impl_imports,
                local_aliases: vec![
                    LocalAlias {
                        scope: 0,
                        name: "aliasCall".to_owned(),
                        target: ArgExpr::Callable(11),
                    },
                    LocalAlias {
                        scope: 0,
                        name: "aliasLocal".to_owned(),
                        target: ArgExpr::Local {
                            scope: 0,
                            name: "runTx".to_owned(),
                        },
                    },
                    LocalAlias {
                        scope: 0,
                        name: "aliasCycle".to_owned(),
                        target: ArgExpr::Local {
                            scope: 0,
                            name: "aliasCycle".to_owned(),
                        },
                    },
                    LocalAlias {
                        scope: 0,
                        name: "aliasUnknown".to_owned(),
                        target: ArgExpr::Unknown,
                    },
                ],
                exports: vec![
                    exp("tx", "runTx", None, None),
                    exp("aliasCall", "aliasCall", None, None),
                    exp("aliasLocal", "aliasLocal", None, None),
                    exp("aliasCycle", "aliasCycle", None, None),
                    exp("aliasUnknown", "aliasUnknown", None, None),
                    exp("pkgImport", "pkgTx", None, None),
                    exp("relMiss", "relMiss", None, None),
                    exp("hopTx", "hopTx", None, None),
                    exp("relReexp", "x", None, Some("./unresolved")),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/barrel.ts".to_owned(),
                exports: vec![exp("tx", "tx", Some(f_impl), Some("./impl"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/pkg_wrap.ts".to_owned(),
                exports: vec![exp("wrap", "withTx", None, Some("@acme/tx"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/star.ts".to_owned(),
                star_reexports: vec![f_impl],
                ..Default::default()
            },
            FileProjection {
                path: "src/ambig.ts".to_owned(),
                star_reexports: vec![f_impl, f_other],
                ..Default::default()
            },
            FileProjection {
                path: "src/other.ts".to_owned(),
                module_callables: other_callables,
                exports: vec![
                    exp("tx", "otherTx", None, None),
                    exp("otherTx", "otherTx", None, None),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/cycle.ts".to_owned(),
                exports: vec![exp("loop", "loop", Some(f_cycle), Some("./cycle"))],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                imports: caller_imports,
                ..Default::default()
            },
        ],
    };

    let opt = |m: &str, e: &str| TransactionHelperOption {
        module: m.to_owned(),
        export: e.to_owned(),
        pool_argument: 0,
        callback_argument: 1,
    };
    let compiled = compile_options(&Options {
        transaction_helpers: vec![
            opt("src/barrel.ts", "tx"),
            opt("src/pkg_wrap.ts", "wrap"),
            opt("src/star.ts", "aliasCall"),
            opt("src/star.ts", "aliasLocal"),
            opt("src/star.ts", "aliasCycle"),
            opt("src/star.ts", "aliasUnknown"),
            opt("src/star.ts", "pkgImport"),
            opt("src/star.ts", "relMiss"),
            opt("src/star.ts", "hopTx"),
            opt("src/star.ts", "relReexp"),
            opt("src/star.ts", "default"),
            opt("src/ambig.ts", "tx"),
            opt("src/cycle.ts", "loop"),
            opt("@pkg/direct", "withTx"),
        ],
        extra_modules: vec![],
    })
    .unwrap();

    let resolver = HelperResolver::build(&project, &compiled);

    assert!(resolver
        .resolve(
            &project,
            f_caller,
            &dummy_site(CallTarget::RepoCallable {
                callee: CallableKey {
                    file: f_impl,
                    callable_id: 10
                },
                specifier: None,
                export_path: None,
                target_export: None,
            })
        )
        .is_some());
    assert!(resolver
        .resolve(
            &project,
            f_caller,
            &dummy_site(CallTarget::RepoCallable {
                callee: CallableKey {
                    file: f_caller,
                    callable_id: 99
                },
                specifier: Some("@pkg/direct".to_owned()),
                export_path: Some("withTx".to_owned()),
                target_export: None,
            })
        )
        .is_some());
    assert!(resolver
        .resolve(
            &project,
            f_caller,
            &dummy_site(CallTarget::PackageExport {
                specifier: "@pkg/direct".to_owned(),
                export_path: "withTx".to_owned(),
            })
        )
        .is_some());
    assert!(resolver
        .resolve(
            &project,
            f_caller,
            &dummy_site(CallTarget::PackageExport {
                specifier: "./barrel".to_owned(),
                export_path: "tx".to_owned(),
            })
        )
        .is_some());
    assert!(resolver
        .resolve(
            &project,
            f_caller,
            &dummy_site(CallTarget::PackageExport {
                specifier: "./pkg_wrap".to_owned(),
                export_path: "wrap".to_owned(),
            })
        )
        .is_some());
    assert!(resolver
        .resolve(&project, f_caller, &dummy_site(CallTarget::Unknown))
        .is_none());
}
