use super::factory_holds::{is_factory_client_call, resolve_call_pools, resolve_factory_checkout};
use super::helpers::HelperResolver;
use super::model::{
    ArgExpr, BindingConstruct, CallSite, CallTarget, CallableKey, ConstructSite, ExportBinding,
    FileId, FileProjection, HeldCheckout, ParamDecl, PoolId, ProjectProjection,
};
use super::options::{compile_options, Options, TransactionFactoryOption};
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;
use rustc_hash::FxHashMap;

fn local(scope: usize, name: &str) -> ArgExpr {
    ArgExpr::Local {
        scope,
        name: name.to_owned(),
    }
}

fn call(caller: u32, offset: u32, callee_expr: ArgExpr) -> CallSite {
    CallSite {
        caller_id: Some(caller),
        line: 1,
        offset,
        end: 0,
        awaited: true,
        callback_join: false,
        source_callee: "call".to_owned(),
        callee_expr,
        arguments: vec![],
        bound_count: 0,
        spread_at: None,
        target: CallTarget::Unknown,
    }
}

fn pool_binding(name: &str, offset: u32) -> BindingConstruct {
    let construct = ConstructSite {
        offset,
        specifier: "pg".to_owned(),
        export_path: "Pool".to_owned(),
        target_file: None,
    };
    BindingConstruct {
        scope: 0,
        name: name.to_owned(),
        construct,
    }
}

fn fixture_project() -> ProjectProjection {
    let q = |i: u32, r| call(10, 11 + i, ArgExpr::Member(Box::new(r), "query".to_owned()));
    let db = FileProjection {
        path: "src/db.ts".to_owned(),
        exports: vec![ExportBinding {
            exported: "beginTx".to_owned(),
            local: "beginTx".to_owned(),
            reexport_file: None,
            reexport_specifier: None,
        }],
        module_callables: FxHashMap::from_iter([("beginTx".to_owned(), 10)]),
        binding_constructs: vec![pool_binding("pool", 5)],
        parameters: ["p0", "p1"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| ParamDecl {
                owner: 10,
                index,
                scope: 10,
                name: name.to_owned(),
            })
            .collect(),
        call_sites: vec![
            q(0, local(0, "pool")),
            q(1, local(10, "p0")),
            q(2, local(10, "p1")),
        ],
        ..Default::default()
    };
    let p = local(0, "callerPool");
    let mut s0 = call(1, 100, local(0, "beginTx"));
    s0.arguments = vec![p.clone(), p.clone()];
    s0.spread_at = Some(1);
    s0.target = CallTarget::RepoCallable {
        callee: CallableKey {
            file: FileId(0),
            callable_id: 10,
        },
        specifier: Some("./db".to_owned()),
        export_path: Some("beginTx".to_owned()),
        target_export: Some("beginTx".to_owned()),
    };
    let pkg = |ep: &str| CallTarget::PackageExport {
        specifier: "@tx/pkg".to_owned(),
        export_path: ep.to_owned(),
    };
    let mut s1 = call(1, 200, local(0, "startExplicit"));
    s1.arguments = vec![p];
    s1.target = pkg("startExplicit");
    let mut s2 = s1.clone();
    s2.offset = 300;
    s2.spread_at = Some(0);
    let mut s3 = call(1, 400, local(0, "startNoArg"));
    s3.target = pkg("startNoArg");
    let caller = FileProjection {
        path: "src/caller.ts".to_owned(),
        binding_constructs: vec![pool_binding("callerPool", 7)],
        call_sites: vec![s0, s1, s2, s3],
        ..Default::default()
    };
    ProjectProjection {
        files: vec![db, caller],
    }
}

#[test]
fn factory_holds_resolve_pools_and_identify_client_calls() {
    let project = fixture_project();
    let f = |m: &str, e: &str, pool_argument, ends: Option<&[&str]>| TransactionFactoryOption {
        module: m.to_owned(),
        export: e.to_owned(),
        pool_argument,
        end_methods: ends.map(|v| v.iter().map(|s| (*s).to_owned()).collect()),
        rollback_on_dispose: false,
        client_property: None,
    };
    let opts = compile_options(&Options {
        transaction_factories: vec![
            f("src/db.ts", "beginTx", None, None),
            f("@tx/pkg", "startExplicit", Some(0), Some(&["finish"])),
            f("@tx/pkg", "startNoArg", None, None),
        ],
        ..Default::default()
    })
    .unwrap();
    let pools = PoolResolver::build(&project, &opts);
    let helpers = HelperResolver::build(&project, &opts);
    let mut summaries = SummaryIndex::build(&project, &opts, &pools, false);
    let ends = vec!["commit".to_owned(), "rollback".to_owned()];
    let mut co = HeldCheckout {
        owner: Some(1),
        client_names: vec!["tx".to_owned()],
        client_scopes: vec![Some(2)],
        hidden_names: vec![],
        hidden_scopes: vec![],
        connect_offset: 100,
        hold_start: 101,
        hold_end: 150,
        factory_end_methods: Some(ends.clone()),
    };
    let f1 = FileId(1);
    let resolved =
        resolve_factory_checkout(&project, &helpers, &pools, &mut summaries, f1, &co, &ends)
            .unwrap();
    let db_pool = PoolId {
        file: FileId(0),
        construct_offset: 5,
    };
    let caller_pool = PoolId {
        file: f1,
        construct_offset: 7,
    };
    assert_eq!(resolved.pools, vec![db_pool, caller_pool]);
    co.factory_end_methods = Some(vec!["finish".to_owned()]);
    assert!(resolve_factory_checkout(
        &project,
        &helpers,
        &pools,
        &mut summaries,
        f1,
        &co,
        &["finish".to_owned()]
    )
    .is_none());

    let sites = &project.file(f1).call_sites;
    assert_eq!(
        resolve_call_pools(&pools, &mut summaries, f1, &sites[1], Some(0)),
        vec![caller_pool]
    );
    assert!(resolve_call_pools(&pools, &mut summaries, f1, &sites[2], Some(0)).is_empty());
    assert!(resolve_call_pools(&pools, &mut summaries, f1, &sites[3], None).is_empty());

    let checkouts = [resolved];
    for (expr, expected) in [
        (local(2, "tx"), true),
        (
            ArgExpr::Member(Box::new(local(2, "tx")), "query".to_owned()),
            true,
        ),
        (
            ArgExpr::Member(Box::new(ArgExpr::Unknown), "query".to_owned()),
            false,
        ),
        (ArgExpr::Unknown, false),
        (local(99, "tx"), false),
    ] {
        assert_eq!(
            is_factory_client_call(&call(1, 110, expr), &checkouts),
            expected
        );
    }
}
