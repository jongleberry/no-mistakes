use super::model::{
    ArgExpr, CallSite, CallTarget, CallableKey, ExportBinding, FileId, FileProjection,
    ImportBinding, ImportKind, LocalAlias, ModuleConstruct, ParamDecl, ProjectProjection,
};
use super::options::{compile_options, Options, TransactionHelperOption};
use super::{check, RULE_ID, TARGET_HELD_POOL_QUERY};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) fn test_exp(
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

pub(super) fn test_imp(
    spec: &str,
    imported: &str,
    kind: ImportKind,
    target_file: Option<FileId>,
) -> ImportBinding {
    ImportBinding {
        specifier: spec.to_owned(),
        imported: imported.to_owned(),
        kind,
        target_file,
    }
}

pub(super) fn test_local(scope: usize, name: &str) -> ArgExpr {
    ArgExpr::Local {
        scope,
        name: name.to_owned(),
    }
}

pub(super) fn test_alias(scope: usize, name: &str, target: ArgExpr) -> LocalAlias {
    LocalAlias {
        scope,
        name: name.to_owned(),
        target,
    }
}

fn helper_opt(
    module: &str,
    export: &str,
    pool_arg: usize,
    cb_arg: usize,
) -> TransactionHelperOption {
    TransactionHelperOption {
        module: module.to_owned(),
        export: export.to_owned(),
        pool_argument: pool_arg,
        callback_argument: cb_arg,
    }
}

#[test]
fn compile_options_validates_entries() {
    let valid = Options {
        transaction_helpers: vec![helper_opt("./src/tx.ts", "withTransaction", 0, 1)],
        extra_modules: vec!["@example/pg".to_owned()],
    };
    let compiled = compile_options(&valid).expect("valid options");
    assert!(compiled.is_pool_module("pg"));
    assert!(compiled.is_pool_module("@example/pg"));
    assert!(compiled
        .lookup_transaction_helper("src/tx.ts", "withTransaction")
        .is_some());

    let empty_module = Options {
        transaction_helpers: vec![helper_opt(" ", "withTransaction", 0, 1)],
        extra_modules: vec![],
    };
    assert!(compile_options(&empty_module).is_err());

    let same_slot = Options {
        transaction_helpers: vec![helper_opt("src/tx.ts", "withTransaction", 0, 0)],
        extra_modules: vec![],
    };
    assert!(compile_options(&same_slot).is_err());

    let duplicate = Options {
        transaction_helpers: vec![
            helper_opt("./src/tx.ts", "withTransaction", 0, 1),
            helper_opt("src/tx.ts", "withTransaction", 1, 0),
        ],
        extra_modules: vec![],
    };
    assert!(compile_options(&duplicate).is_err());

    let empty_extra = Options {
        transaction_helpers: vec![],
        extra_modules: vec!["".to_owned()],
    };
    assert!(compile_options(&empty_extra).is_err());
}

#[test]
fn reports_passed_pool_and_skips_same_file_and_cycles() {
    let db_id = FileId(0);
    let helper_id = FileId(1);
    let orders_id = FileId(2);

    let db_file = FileProjection {
        path: "src/db.ts".to_owned(),
        module_constructs: vec![ModuleConstruct {
            name: "pool".to_owned(),
            offset: 20,
            specifier: "pg".to_owned(),
            export_path: "Pool".to_owned(),
            target_file: None,
        }],
        exports: vec![ExportBinding {
            exported: "pool".to_owned(),
            local: "pool".to_owned(),
            reexport_file: None,
            reexport_specifier: None,
        }],
        ..Default::default()
    };

    let helper_file = FileProjection {
        path: "src/helper.ts".to_owned(),
        parameters: vec![
            ParamDecl {
                owner: 10,
                index: 0,
                scope: 1,
                name: "db".to_owned(),
            },
            ParamDecl {
                owner: 20,
                index: 0,
                scope: 2,
                name: "db".to_owned(),
            },
        ],
        call_sites: vec![
            CallSite {
                caller_id: Some(10),
                line: 3,
                offset: 50,
                source_callee: "db.query".to_owned(),
                callee_expr: ArgExpr::Member(
                    Box::new(ArgExpr::Local {
                        scope: 1,
                        name: "db".to_owned(),
                    }),
                    "query".to_owned(),
                ),
                arguments: vec![],
                spread_at: None,
                target: CallTarget::Unknown,
            },
            CallSite {
                caller_id: Some(20),
                line: 7,
                offset: 90,
                source_callee: "cycle".to_owned(),
                callee_expr: ArgExpr::Local {
                    scope: 0,
                    name: "cycle".to_owned(),
                },
                arguments: vec![ArgExpr::Local {
                    scope: 2,
                    name: "db".to_owned(),
                }],
                spread_at: None,
                target: CallTarget::RepoCallable {
                    callee: CallableKey {
                        file: helper_id,
                        callable_id: 20,
                    },
                    specifier: None,
                    export_path: None,
                    target_export: Some("cycle".to_owned()),
                },
            },
        ],
        ..Default::default()
    };

    let mut orders_imports = FxHashMap::default();
    orders_imports.insert(
        "pool".to_owned(),
        ImportBinding {
            target_file: Some(db_id),
            specifier: "./db".to_owned(),
            imported: "pool".to_owned(),
            kind: ImportKind::Named,
        },
    );

    let orders_file = FileProjection {
        path: "src/orders.ts".to_owned(),
        imports: orders_imports,
        call_sites: vec![
            CallSite {
                caller_id: Some(1),
                line: 5,
                offset: 100,
                source_callee: "withTransaction".to_owned(),
                callee_expr: ArgExpr::Local {
                    scope: 0,
                    name: "withTransaction".to_owned(),
                },
                arguments: vec![
                    ArgExpr::Local {
                        scope: 0,
                        name: "pool".to_owned(),
                    },
                    ArgExpr::Callable(2),
                ],
                spread_at: None,
                target: CallTarget::PackageExport {
                    specifier: "@acme/tx".to_owned(),
                    export_path: "withTransaction".to_owned(),
                },
            },
            CallSite {
                caller_id: Some(2),
                line: 6,
                offset: 140,
                source_callee: "loadLines".to_owned(),
                callee_expr: ArgExpr::Local {
                    scope: 0,
                    name: "loadLines".to_owned(),
                },
                arguments: vec![ArgExpr::Local {
                    scope: 0,
                    name: "pool".to_owned(),
                }],
                spread_at: None,
                target: CallTarget::RepoCallable {
                    callee: CallableKey {
                        file: helper_id,
                        callable_id: 10,
                    },
                    specifier: Some("./helper".to_owned()),
                    export_path: Some("loadLines".to_owned()),
                    target_export: Some("loadLines".to_owned()),
                },
            },
            CallSite {
                caller_id: Some(2),
                line: 7,
                offset: 170,
                source_callee: "cycle".to_owned(),
                callee_expr: ArgExpr::Local {
                    scope: 0,
                    name: "cycle".to_owned(),
                },
                arguments: vec![ArgExpr::Local {
                    scope: 0,
                    name: "pool".to_owned(),
                }],
                spread_at: None,
                target: CallTarget::RepoCallable {
                    callee: CallableKey {
                        file: helper_id,
                        callable_id: 20,
                    },
                    specifier: Some("./helper".to_owned()),
                    export_path: Some("cycle".to_owned()),
                    target_export: Some("cycle".to_owned()),
                },
            },
        ],
        ..Default::default()
    };

    let project = ProjectProjection {
        files: vec![db_file, helper_file, orders_file],
    };
    let compiled = compile_options(&Options {
        transaction_helpers: vec![helper_opt("@acme/tx", "withTransaction", 0, 1)],
        extra_modules: vec![],
    })
    .unwrap();
    let selected: FxHashSet<FileId> = [db_id, helper_id, orders_id].into_iter().collect();
    let findings = check(&project, &compiled, &selected, None);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule, RULE_ID);
    assert_eq!(findings[0].file, "src/orders.ts");
    assert_eq!(findings[0].line, 6);
    assert_eq!(findings[0].target.as_deref(), Some(TARGET_HELD_POOL_QUERY));
}
