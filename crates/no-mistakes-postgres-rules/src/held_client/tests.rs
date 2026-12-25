use super::model::{
    ArgExpr, BindingConstruct, CallSite, CallTarget, CallableKey, ConstructSite, ExportBinding,
    FileId, FileProjection, HeldCheckout, ImportBinding, ImportKind, LocalAlias, ParamDecl,
    ProjectProjection, ReturnExpr,
};
use super::options::{compile_options, Options, TransactionHelperOption};
use super::{check, RULE_ID, TARGET_EXTERNAL_CALL, TARGET_HELD_POOL_QUERY};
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
        pool_argument: Some(pool_arg),
        callback_argument: cb_arg,
    }
}

fn pool_construct(scope: usize, name: &str, offset: u32) -> BindingConstruct {
    BindingConstruct {
        scope,
        name: name.to_owned(),
        construct: ConstructSite {
            offset,
            specifier: "pg".to_owned(),
            export_path: "Pool".to_owned(),
            target_file: None,
        },
    }
}

#[test]
fn compile_options_validates_entries() {
    let valid = Options {
        transaction_helpers: vec![helper_opt("./src/tx.ts", "withTransaction", 0, 1)],
        extra_modules: vec!["@example/pg".to_owned()],
        external_modules: vec!["@example/metrics".to_owned(), "pg".to_owned()],
        allow_modules: vec!["openai".to_owned()],
        ..Default::default()
    };
    let compiled = compile_options(&valid).expect("valid options");
    assert!(compiled.is_pool_module("pg"));
    assert!(compiled.is_pool_module("@example/pg"));
    assert!(compiled.is_external_module("ioredis"));
    assert!(compiled.is_external_module("@example/metrics"));
    assert!(!compiled.is_external_module("openai"));
    assert!(!compiled.is_external_module("pg"));
    assert!(!compiled.is_external_module("@example/pg"));
    assert!(compiled
        .lookup_transaction_helper("src/tx.ts", "withTransaction")
        .is_some());

    let empty_module = Options {
        transaction_helpers: vec![helper_opt(" ", "withTransaction", 0, 1)],
        ..Default::default()
    };
    assert!(compile_options(&empty_module).is_err());

    let same_slot = Options {
        transaction_helpers: vec![helper_opt("src/tx.ts", "withTransaction", 0, 0)],
        ..Default::default()
    };
    assert!(compile_options(&same_slot).is_err());

    let duplicate = Options {
        transaction_helpers: vec![
            helper_opt("./src/tx.ts", "withTransaction", 0, 1),
            helper_opt("src/tx.ts", "withTransaction", 1, 0),
        ],
        ..Default::default()
    };
    assert!(compile_options(&duplicate).is_err());

    let empty_extra = Options {
        extra_modules: vec!["".to_owned()],
        ..Default::default()
    };
    assert!(compile_options(&empty_extra).is_err());

    let empty_ext = Options {
        external_modules: vec!["  ".to_owned()],
        ..Default::default()
    };
    assert!(compile_options(&empty_ext).is_err());

    let empty_allow = Options {
        allow_modules: vec!["".to_owned()],
        ..Default::default()
    };
    assert!(compile_options(&empty_allow).is_err());
}

#[test]
fn reports_passed_pool_and_skips_same_file_and_cycles() {
    let db_id = FileId(0);
    let helper_id = FileId(1);
    let orders_id = FileId(2);

    let db_file = FileProjection {
        path: "src/db.ts".to_owned(),
        binding_constructs: vec![pool_construct(0, "pool", 20)],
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
                end: 0,
                awaited: false,
                callback_join: false,
                source_callee: "db.query".to_owned(),
                callee_expr: ArgExpr::Member(Box::new(test_local(1, "db")), "query".to_owned()),
                arguments: vec![],
                bound_count: 0,
                spread_at: None,
                target: CallTarget::Unknown,
            },
            CallSite {
                caller_id: Some(20),
                line: 7,
                offset: 90,
                end: 0,
                awaited: false,
                callback_join: false,
                source_callee: "cycle".to_owned(),
                callee_expr: test_local(0, "cycle"),
                arguments: vec![test_local(2, "db")],
                bound_count: 0,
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
                end: 0,
                awaited: false,
                callback_join: false,
                source_callee: "withTransaction".to_owned(),
                callee_expr: test_local(0, "withTransaction"),
                arguments: vec![test_local(0, "pool"), ArgExpr::Callable(2)],
                bound_count: 0,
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
                end: 0,
                awaited: true,
                callback_join: false,
                source_callee: "loadLines".to_owned(),
                callee_expr: test_local(0, "loadLines"),
                arguments: vec![test_local(0, "pool")],
                bound_count: 0,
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
                end: 0,
                awaited: true,
                callback_join: false,
                source_callee: "cycle".to_owned(),
                callee_expr: test_local(0, "cycle"),
                arguments: vec![test_local(0, "pool")],
                bound_count: 0,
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
        ..Default::default()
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

#[test]
fn reports_connect_checkout_with_factory_and_external_fetch() {
    let factory_id = FileId(0);
    let notify_id = FileId(1);
    let app_id = FileId(2);

    let mut factory_returns = FxHashMap::default();
    factory_returns.insert(
        1,
        vec![ReturnExpr::Construct(ConstructSite {
            offset: 30,
            specifier: "pg".to_owned(),
            export_path: "Pool".to_owned(),
            target_file: None,
        })],
    );
    let factory_file = FileProjection {
        path: "src/factory.ts".to_owned(),
        callable_returns: factory_returns,
        ..Default::default()
    };

    let notify_file = FileProjection {
        path: "src/notify.ts".to_owned(),
        call_sites: vec![CallSite {
            caller_id: Some(5),
            line: 2,
            offset: 40,
            end: 0,
            awaited: false,
            callback_join: false,
            source_callee: "fetch".to_owned(),
            callee_expr: test_local(0, "fetch"),
            arguments: vec![],
            bound_count: 0,
            spread_at: None,
            target: CallTarget::Unknown,
        }],
        ..Default::default()
    };

    let app_file = FileProjection {
        path: "src/app.ts".to_owned(),
        local_aliases: vec![LocalAlias {
            scope: 1,
            name: "pool".to_owned(),
            target: ArgExpr::Call(100),
        }],
        held_checkouts: vec![HeldCheckout {
            owner: Some(1),
            client_names: vec!["client".to_owned()],
            client_scopes: vec![None],
            hidden_names: vec![],
            hidden_scopes: vec![],
            connect_offset: 130,
            hold_start: 145,
            hold_end: 250,
            factory_end_methods: None,
        }],
        call_sites: vec![
            CallSite {
                caller_id: Some(1),
                line: 2,
                offset: 100,
                end: 0,
                awaited: false,
                callback_join: false,
                source_callee: "createPool".to_owned(),
                callee_expr: test_local(0, "createPool"),
                arguments: vec![],
                bound_count: 0,
                spread_at: None,
                target: CallTarget::RepoCallable {
                    callee: CallableKey {
                        file: factory_id,
                        callable_id: 1,
                    },
                    specifier: Some("./factory".to_owned()),
                    export_path: Some("createPool".to_owned()),
                    target_export: Some("createPool".to_owned()),
                },
            },
            CallSite {
                caller_id: Some(1),
                line: 3,
                offset: 130,
                end: 0,
                awaited: true,
                callback_join: false,
                source_callee: "pool.connect".to_owned(),
                callee_expr: ArgExpr::Member(Box::new(test_local(1, "pool")), "connect".to_owned()),
                arguments: vec![],
                bound_count: 0,
                spread_at: None,
                target: CallTarget::Unknown,
            },
            CallSite {
                caller_id: Some(1),
                line: 5,
                offset: 180,
                end: 0,
                awaited: true,
                callback_join: false,
                source_callee: "notify".to_owned(),
                callee_expr: test_local(0, "notify"),
                arguments: vec![],
                bound_count: 0,
                spread_at: None,
                target: CallTarget::RepoCallable {
                    callee: CallableKey {
                        file: notify_id,
                        callable_id: 5,
                    },
                    specifier: Some("./notify".to_owned()),
                    export_path: Some("notify".to_owned()),
                    target_export: Some("notify".to_owned()),
                },
            },
            CallSite {
                caller_id: Some(1),
                line: 6,
                offset: 210,
                end: 0,
                awaited: false,
                callback_join: false,
                source_callee: "notify".to_owned(),
                callee_expr: test_local(0, "notify"),
                arguments: vec![],
                bound_count: 0,
                spread_at: None,
                target: CallTarget::RepoCallable {
                    callee: CallableKey {
                        file: notify_id,
                        callable_id: 5,
                    },
                    specifier: Some("./notify".to_owned()),
                    export_path: Some("notify".to_owned()),
                    target_export: Some("notify".to_owned()),
                },
            },
        ],
        ..Default::default()
    };

    let project = ProjectProjection {
        files: vec![factory_file, notify_file, app_file],
    };
    let compiled = compile_options(&Options::default()).unwrap();
    let selected: FxHashSet<FileId> = [app_id].into_iter().collect();
    let findings = check(&project, &compiled, &selected, None);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 5);
    assert_eq!(findings[0].target.as_deref(), Some(TARGET_EXTERNAL_CALL));
}

#[test]
fn compile_options_handles_bun_redis_allow_external_and_pool() {
    let default_opts = compile_options(&Options::default()).unwrap();
    assert!(!default_opts.is_external_module("bun"));
    assert!(default_opts.is_bun_redis_external());

    let allow_bun = compile_options(&Options {
        allow_modules: vec!["bun".to_owned()],
        ..Default::default()
    })
    .unwrap();
    assert!(!allow_bun.is_bun_redis_external());
    assert!(allow_bun.exempt_external_modules[0].is_some());

    let external_and_allow = compile_options(&Options {
        external_modules: vec!["bun".to_owned()],
        allow_modules: vec!["bun".to_owned()],
        ..Default::default()
    })
    .unwrap();
    assert!(!external_and_allow.is_external_module("bun"));
    assert!(!external_and_allow.is_bun_redis_external());

    let pool_bun = compile_options(&Options {
        extra_modules: vec!["bun".to_owned()],
        allow_modules: vec!["bun".to_owned()],
        ..Default::default()
    })
    .unwrap();
    assert!(!pool_bun.is_bun_redis_external());
    assert!(pool_bun.exempt_external_modules[0].is_none());
}
