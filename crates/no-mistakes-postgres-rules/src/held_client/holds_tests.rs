use super::helpers::HelperResolver;
use super::holds::{collect_held_callbacks, collect_held_checkouts};
use super::model::{
    ArgExpr, CallSite, CallTarget, FileId, FileProjection, HeldCheckout, ProjectProjection,
};
use super::options::{compile_options, Options, TransactionHelperOption};
use super::pools::PoolResolver;
use super::summaries::SummaryIndex;
use rustc_hash::FxHashSet;

fn local(scope: usize, name: &str) -> ArgExpr {
    ArgExpr::Local {
        scope,
        name: name.to_owned(),
    }
}

fn member(inner: ArgExpr, prop: &str) -> ArgExpr {
    ArgExpr::Member(Box::new(inner), prop.to_owned())
}

fn site(offset: u32, callee_expr: ArgExpr, target: CallTarget) -> CallSite {
    CallSite {
        caller_id: None,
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
        target,
    }
}

#[test]
fn configured_helper_holds_its_callback_for_an_unknown_pool_but_not_spreads_or_generators() {
    let f_caller = FileId(0);
    let mut generators = FxHashSet::default();
    generators.insert(50);

    let tx_target = CallTarget::PackageExport {
        specifier: "@tx/lib".to_owned(),
        export_path: "withTx".to_owned(),
    };
    let project = ProjectProjection {
        files: vec![FileProjection {
            path: "src/caller.ts".to_owned(),
            generator_callables: generators,
            held_checkouts: vec![
                HeldCheckout {
                    owner: None,
                    client_names: vec!["c1".to_owned()],
                    client_scopes: vec![None],
                    hidden_names: vec![],
                    hidden_scopes: vec![],
                    connect_offset: 1,
                    hold_start: 2,
                    hold_end: 10,
                    factory_end_methods: None,
                },
                HeldCheckout {
                    owner: None,
                    client_names: vec!["c2".to_owned()],
                    client_scopes: vec![None],
                    hidden_names: vec![],
                    hidden_scopes: vec![],
                    connect_offset: 2,
                    hold_start: 3,
                    hold_end: 10,
                    factory_end_methods: None,
                },
                HeldCheckout {
                    owner: None,
                    client_names: vec!["c3".to_owned()],
                    client_scopes: vec![None],
                    hidden_names: vec![],
                    hidden_scopes: vec![],
                    connect_offset: 3,
                    hold_start: 4,
                    hold_end: 10,
                    factory_end_methods: None,
                },
            ],
            call_sites: vec![
                site(1, local(0, "connect"), CallTarget::Unknown),
                site(2, member(local(0, "pool"), "query"), CallTarget::Unknown),
                site(
                    3,
                    member(local(0, "notPool"), "connect"),
                    CallTarget::Unknown,
                ),
                CallSite {
                    caller_id: None,
                    line: 1,
                    offset: 10,
                    end: 0,
                    awaited: true,
                    callback_join: false,
                    source_callee: "withTx".to_owned(),
                    callee_expr: ArgExpr::Unknown,
                    arguments: vec![local(0, "p"), ArgExpr::Callable(1)],
                    bound_count: 0,
                    spread_at: Some(0),
                    target: tx_target.clone(),
                },
                CallSite {
                    caller_id: None,
                    line: 2,
                    offset: 20,
                    end: 0,
                    awaited: true,
                    callback_join: false,
                    source_callee: "withTx".to_owned(),
                    callee_expr: ArgExpr::Unknown,
                    arguments: vec![local(0, "p"), ArgExpr::Unknown],
                    bound_count: 0,
                    spread_at: None,
                    target: tx_target.clone(),
                },
                CallSite {
                    caller_id: None,
                    line: 3,
                    offset: 30,
                    end: 0,
                    awaited: true,
                    callback_join: false,
                    source_callee: "withTx".to_owned(),
                    callee_expr: ArgExpr::Unknown,
                    arguments: vec![local(0, "p"), ArgExpr::Callable(50)],
                    bound_count: 0,
                    spread_at: None,
                    target: tx_target.clone(),
                },
                CallSite {
                    caller_id: None,
                    line: 4,
                    offset: 40,
                    end: 0,
                    awaited: true,
                    callback_join: false,
                    source_callee: "withTx".to_owned(),
                    callee_expr: ArgExpr::Unknown,
                    arguments: vec![local(0, "notPool"), ArgExpr::Callable(51)],
                    bound_count: 0,
                    spread_at: None,
                    target: tx_target,
                },
            ],
            ..Default::default()
        }],
    };
    let opts = compile_options(&Options {
        transaction_helpers: vec![TransactionHelperOption {
            module: "@tx/lib".to_owned(),
            export: "withTx".to_owned(),
            pool_argument: Some(0),
            callback_argument: 1,
        }],
        ..Default::default()
    })
    .unwrap();
    let pools = PoolResolver::build(&project, &opts);
    let helpers = HelperResolver::build(&project, &opts);
    let mut summaries = SummaryIndex::build(&project, &opts, &pools, false);
    assert!(
        collect_held_checkouts(&project, &helpers, &pools, &mut summaries, f_caller).is_empty()
    );
    // `notPool` is a name of unknown origin, so calling `connect` on it above is no
    // checkout. `withTx` is different: the configuration says that it holds a client
    // while its callback runs, whatever pool it gets. Without `poolArgument` such a
    // helper always held its callback. No pool is known here, so none is listed.
    let held = collect_held_callbacks(&project, &helpers, &pools, &mut summaries, f_caller);
    assert_eq!(held.keys().copied().collect::<Vec<_>>(), [51]);
    assert!(held[&51].pools.is_empty());
}
