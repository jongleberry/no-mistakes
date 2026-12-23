use super::model::{
    ArgExpr, BindingConstruct, CallSite, CallTarget, CallableKey, ConstructSite, FileId,
    FileProjection, ImportKind, PoolId, ProjectProjection, ReturnExpr,
};
use super::options::{compile_options, Options};
use super::pool_factory::resolve_factory_call;
use super::pools::{ExprResolution, PoolResolver};
use super::tests::{test_alias as alias, test_exp as exp, test_imp as imp, test_local as local};
use rustc_hash::{FxHashMap, FxHashSet};

fn site(offset: u32, target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
        line: 1,
        offset,
        end: 0,
        awaited: true,
        callback_join: false,
        source_callee: "call".to_owned(),
        callee_expr: ArgExpr::Unknown,
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target,
    }
}

fn repo_target(file: FileId, callable_id: u32) -> CallTarget {
    CallTarget::RepoCallable {
        callee: CallableKey { file, callable_id },
        specifier: None,
        export_path: None,
        target_export: None,
    }
}

fn pg_ctor(offset: u32) -> ConstructSite {
    ConstructSite {
        offset,
        specifier: "pg".to_owned(),
        export_path: "Pool".to_owned(),
        target_file: None,
    }
}

#[test]
fn pool_factory_covers_fresh_existing_aliases_chains_generators_and_cycles() {
    let (f_db, f_factory, f_caller) = (FileId(0), FileId(1), FileId(2));
    let ns_pool = ArgExpr::Member(Box::new(local(0, "nsDb")), "pool".to_owned());
    let factory_returns = FxHashMap::from_iter([
        (1, vec![ReturnExpr::Construct(pg_ctor(10))]),
        (2, vec![ReturnExpr::Expr(local(1, "localPool"))]),
        (3, vec![ReturnExpr::Expr(local(0, "shared"))]),
        (4, vec![ReturnExpr::Expr(local(2, "aliasLocal"))]),
        (5, vec![ReturnExpr::Expr(local(2, "aliasCycle"))]),
        (6, vec![ReturnExpr::Expr(ArgExpr::Call(30))]),
        (7, vec![ReturnExpr::Expr(ArgExpr::Call(31))]),
        (8, vec![ReturnExpr::Expr(ns_pool)]),
        (9, vec![ReturnExpr::Expr(ArgExpr::Unknown)]),
        (10, vec![ReturnExpr::Expr(ArgExpr::Call(32))]),
        (11, vec![ReturnExpr::Expr(local(0, "missingMod"))]),
        (14, vec![ReturnExpr::Expr(local(0, "selfPool"))]),
        (
            15,
            vec![
                ReturnExpr::Expr(local(0, "shared")),
                ReturnExpr::Expr(local(0, "alt")),
            ],
        ),
    ]);

    let project = ProjectProjection {
        files: vec![
            FileProjection {
                path: "src/db.ts".to_owned(),
                binding_constructs: vec![
                    BindingConstruct {
                        scope: 0,
                        name: "pool".to_owned(),
                        construct: pg_ctor(1),
                    },
                    BindingConstruct {
                        scope: 0,
                        name: "alt".to_owned(),
                        construct: pg_ctor(2),
                    },
                ],
                exports: vec![
                    exp("pool", "pool", None, None),
                    exp("alt", "alt", None, None),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/factory.ts".to_owned(),
                imports: FxHashMap::from_iter([
                    (
                        "nsDb".to_owned(),
                        imp("./db", "*", ImportKind::Namespace, Some(f_db)),
                    ),
                    (
                        "shared".to_owned(),
                        imp("./db", "pool", ImportKind::Named, Some(f_db)),
                    ),
                    (
                        "alt".to_owned(),
                        imp("./db", "alt", ImportKind::Named, Some(f_db)),
                    ),
                ]),
                binding_constructs: vec![BindingConstruct {
                    scope: 1,
                    name: "localPool".to_owned(),
                    construct: pg_ctor(20),
                }],
                local_aliases: vec![
                    alias(0, "selfPool", ArgExpr::Call(33)),
                    alias(2, "aliasLocal", local(0, "shared")),
                    alias(2, "aliasCycle", local(2, "aliasCycle")),
                ],
                callable_returns: factory_returns,
                generator_callables: FxHashSet::from_iter([12]),
                call_sites: vec![
                    site(30, repo_target(f_factory, 1)),
                    site(31, CallTarget::Unknown),
                    site(32, repo_target(f_factory, 10)),
                    site(33, repo_target(f_factory, 14)),
                ],
                ..Default::default()
            },
            FileProjection {
                path: "src/caller.ts".to_owned(),
                call_sites: (1..=15)
                    .map(|id| {
                        let t = if id == 13 {
                            CallTarget::Unknown
                        } else {
                            repo_target(f_factory, id)
                        };
                        site(100 + id, t)
                    })
                    .collect(),
                ..Default::default()
            },
        ],
    };

    let opts = compile_options(&Options::default()).unwrap();
    let resolver = PoolResolver::build(&project, &opts);
    let shared = ExprResolution::Pool(PoolId {
        file: f_db,
        construct_offset: 1,
    });
    let fresh = |offset| {
        ExprResolution::Pool(PoolId {
            file: f_caller,
            construct_offset: offset,
        })
    };
    let other = ExprResolution::Other;

    assert!(resolve_factory_call(&resolver, f_caller, 101).is_some());
    for (offset, want) in [
        (101, fresh(101)),
        (102, fresh(102)),
        (103, shared),
        (104, shared),
        (105, other),
        (106, fresh(106)),
        (107, other),
        (108, shared),
        (109, other),
        (110, other),
        (111, other),
        (112, other),
        (113, other),
        (114, other),
        (115, other),
    ] {
        assert_eq!(
            resolver.resolve_expr(f_caller, None, &ArgExpr::Call(offset)),
            want
        );
    }
}
