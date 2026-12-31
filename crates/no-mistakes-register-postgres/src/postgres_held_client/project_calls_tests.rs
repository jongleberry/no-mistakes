use super::project_calls::{project_arg_expr, project_call_sites};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression, ValueFlowFacts,
};
use no_mistakes_core::codebase::dependencies::graph::{
    test_support::from_typed_maps, ResolvedCallSite, ResolvedCallTarget,
};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{ArgExpr, CallTarget, CallableKey, FileId};
use std::path::PathBuf;
use std::sync::Arc;

fn named(scope: usize, name: &str) -> ValueExpression {
    ValueExpression::Named {
        name: name.to_owned(),
        scope: Some(scope),
        offset: 0,
        context: None,
    }
}

fn make_call(offset: u32, end: u32, callee: ValueExpression) -> ValueCall {
    ValueCall {
        offset,
        end,
        source_callee: "fn".to_owned(),
        context: None,
        callee,
        arguments: Arc::new(vec![]),
        last_argument_literal: false,
        bound: false,
        spread_at: None,
        once: false,
        repeated: false,
    }
}

fn make_site(
    offset: u32,
    target: ResolvedCallTarget,
    alternatives: Vec<ResolvedCallSite>,
) -> ResolvedCallSite {
    let mut site = ResolvedCallSite {
        file: Arc::from(std::path::Path::new("/repo/src/a.ts")),
        caller: None,
        caller_id: None,
        line: 1,
        offset,
        invocation: InvocationKind::Call,
        source_callee: Arc::from("fn"),
        target,
        extras: None,
        target_node: None,
    };
    if !alternatives.is_empty() {
        site.extras.get_or_insert_with(Box::default).alternatives = alternatives;
    }
    site
}

fn global_site(offset: u32, name: &str, alts: Vec<ResolvedCallSite>) -> ResolvedCallSite {
    make_site(
        offset,
        ResolvedCallTarget::Global {
            name: Arc::from(name),
        },
        alts,
    )
}

fn repo_site(offset: u32, file: PathBuf, scope: &str) -> ResolvedCallSite {
    make_site(
        offset,
        ResolvedCallTarget::RepositoryFunction {
            file: Arc::from(file.as_path()),
            scope: Arc::from(scope),
        },
        vec![],
    )
}

#[test]
fn project_call_sites_handles_deferred_alternatives_and_callable_lookup_fallback() {
    let caller = PathBuf::from("/repo/src/a.ts");
    let target = PathBuf::from("/repo/src/b.ts");
    let missing = PathBuf::from("/repo/src/missing.ts");

    let mut target_facts = TsFileFacts::default();
    target_facts
        .callable_bindings
        .push((0, "helper".to_owned(), CallableId(7)));

    let mut facts = CheckFactMap::default();
    let mut file = CheckFileFacts::default();
    file.ts = Arc::new(target_facts);
    facts.ts.insert(target.clone(), Arc::new(file));

    let path_to_id =
        FxHashMap::from_iter([(caller.clone(), FileId(0)), (target.clone(), FileId(1))]);

    let mut flow = ValueFlowFacts::default();
    flow.deferred_calls.insert(10);
    for (offset, name) in [
        (10, "deferred"),
        (20, "alt"),
        (30, "modFn"),
        (40, "repoMissFile"),
        (50, "repoMissScope"),
        (60, "repoHit"),
    ] {
        flow.calls
            .push(Arc::new(make_call(offset, offset + 5, named(0, name))));
    }

    let sites = vec![
        global_site(10, "g", vec![]),
        global_site(20, "g", vec![global_site(20, "g", vec![])]),
        make_site(
            30,
            ResolvedCallTarget::ModuleExport {
                specifier: Arc::from("./b"),
                export_path: Arc::from("helper"),
                repository_target: Some(Box::new((
                    Arc::from(target.as_path()),
                    Arc::from("helper"),
                ))),
                callable_id: None,
            },
            vec![],
        ),
        repo_site(40, missing, "x"),
        repo_site(50, target.clone(), "missing"),
        repo_site(60, target.clone(), "helper"),
    ];

    let graph = from_typed_maps(
        PathBuf::from("/repo"),
        FxHashMap::default(),
        FxHashMap::default(),
    );
    let projected = project_call_sites(&caller, &sites, &flow, &graph, &path_to_id, &facts);
    let is_helper = |t: &CallTarget| {
        matches!(
            t,
            CallTarget::RepoCallable {
                callee: CallableKey {
                    file: FileId(1),
                    callable_id: 7
                },
                ..
            }
        )
    };
    assert_eq!(projected.len(), 5);
    assert_eq!(projected[0].target, CallTarget::Unknown);
    assert!(is_helper(&projected[1].target));
    assert_eq!(projected[2].target, CallTarget::Unknown);
    assert_eq!(projected[3].target, CallTarget::Unknown);
    assert!(is_helper(&projected[4].target));
    assert!(matches!(projected[0].callee_expr, ArgExpr::Local { .. }));
    assert_eq!(
        project_arg_expr(&ValueExpression::Awaited(Arc::new(ValueExpression::Call(
            42, 50
        )))),
        ArgExpr::Call(42)
    );
}

#[test]
fn spread_in_bound_layer_keeps_prefix_out_of_direct_arguments() {
    let caller = PathBuf::from("/repo/src/a.ts");
    let mut flow = ValueFlowFacts::default();
    let mut inner = make_call(10, 15, named(0, "finish"));
    inner.bound = true;
    inner.arguments = Arc::new(vec![named(0, "client")]);
    let mut outer = make_call(20, 25, ValueExpression::Call(10, 15));
    outer.bound = true;
    outer.spread_at = Some(0);
    let mut invoke = make_call(30, 35, ValueExpression::Call(20, 25));
    invoke.arguments = Arc::new(vec![named(0, "other")]);
    flow.calls.extend([inner, outer, invoke].map(Arc::new));

    let sites = [global_site(30, "run", vec![])];
    let graph = from_typed_maps(
        PathBuf::from("/repo"),
        FxHashMap::default(),
        FxHashMap::default(),
    );
    let projected = project_call_sites(
        &caller,
        &sites,
        &flow,
        &graph,
        &FxHashMap::default(),
        &CheckFactMap::default(),
    );
    assert_eq!(
        (projected[0].spread_at, projected[0].bound_count),
        (Some(1), 1)
    );
}
