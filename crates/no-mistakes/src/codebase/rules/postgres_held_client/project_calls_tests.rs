use super::project_calls::{project_arg_expr, project_call_sites};
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::dependencies::extract::{
    CallableId, InvocationKind, ValueCall, ValueExpression, ValueFlowFacts,
};
use crate::codebase::dependencies::graph::{
    test_support::from_typed_maps, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashMap;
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
    ResolvedCallSite {
        file: PathBuf::from("/repo/src/a.ts"),
        caller: None,
        caller_id: None,
        line: 1,
        offset,
        invocation: InvocationKind::Call,
        source_callee: "fn".to_owned(),
        target,
        alternatives,
        returned_from: vec![],
        typed_from: vec![],
        returned_member_from: vec![],
        target_node: None,
    }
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
    facts.ts.insert(
        target.clone(),
        Arc::new(CheckFileFacts {
            ts: Arc::new(target_facts),
            ..Default::default()
        }),
    );

    let mut path_to_id = FxHashMap::default();
    path_to_id.insert(caller.clone(), FileId(0));
    path_to_id.insert(target.clone(), FileId(1));

    let mut flow = ValueFlowFacts::default();
    flow.deferred_calls.insert(10);
    flow.calls.push(Arc::new(make_call(10, 15, named(0, "deferred"))));
    flow.calls.push(Arc::new(make_call(20, 25, named(0, "alt"))));
    flow.calls.push(Arc::new(make_call(30, 35, named(0, "modFn"))));
    flow.calls.push(Arc::new(make_call(40, 45, named(0, "repoMissFile"))));
    flow.calls.push(Arc::new(make_call(50, 55, named(0, "repoMissScope"))));
    flow.calls.push(Arc::new(make_call(60, 65, named(0, "repoHit"))));

    let alt_site = make_site(20, ResolvedCallTarget::Global { name: "g".to_owned() }, vec![]);
    let sites = vec![
        make_site(10, ResolvedCallTarget::Global { name: "g".to_owned() }, vec![]),
        make_site(20, ResolvedCallTarget::Global { name: "g".to_owned() }, vec![alt_site]),
        make_site(
            30,
            ResolvedCallTarget::ModuleExport {
                specifier: "./b".to_owned(),
                export_path: "helper".to_owned(),
                repository_target: Some((target.clone(), "helper".to_owned())),
                callable_id: None,
            },
            vec![],
        ),
        make_site(
            40,
            ResolvedCallTarget::RepositoryFunction {
                file: missing,
                scope: "x".to_owned(),
            },
            vec![],
        ),
        make_site(
            50,
            ResolvedCallTarget::RepositoryFunction {
                file: target.clone(),
                scope: "missing".to_owned(),
            },
            vec![],
        ),
        make_site(
            60,
            ResolvedCallTarget::RepositoryFunction {
                file: target.clone(),
                scope: "helper".to_owned(),
            },
            vec![],
        ),
    ];

    let graph = from_typed_maps(PathBuf::from("/repo"), FxHashMap::default(), FxHashMap::default());
    let projected = project_call_sites(&caller, &sites, &flow, &graph, &path_to_id, &facts);
    assert_eq!(projected.len(), 5);
    assert_eq!(projected[0].target, CallTarget::Unknown);
    assert!(matches!(
        projected[1].target,
        CallTarget::RepoCallable {
            callee: CallableKey {
                file: FileId(1),
                callable_id: 7
            },
            ..
        }
    ));
    assert_eq!(projected[2].target, CallTarget::Unknown);
    assert_eq!(projected[3].target, CallTarget::Unknown);
    assert!(matches!(
        projected[4].target,
        CallTarget::RepoCallable {
            callee: CallableKey {
                file: FileId(1),
                callable_id: 7
            },
            ..
        }
    ));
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

    let sites = [make_site(
        30,
        ResolvedCallTarget::Global {
            name: "run".to_owned(),
        },
        vec![],
    )];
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
    assert_eq!(projected[0].spread_at, Some(1));
    assert_eq!(projected[0].bound_count, 1);
}
