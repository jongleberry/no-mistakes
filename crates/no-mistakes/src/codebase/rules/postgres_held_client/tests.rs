use super::project_bound::effective_arguments;
use super::project_calls::project_call_sites;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::dependencies::extract::{
    CallableId, ExportedBinding, ImportedBinding, ImportedBindingKind, InvocationKind,
    ValueBinding, ValueCall, ValueExpression, ValueFlowFacts,
};
use crate::codebase::dependencies::graph::{
    test_support::from_typed_maps, ImportTarget, ResolvedCallSite, ResolvedCallTarget,
};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::{FxHashMap, FxHashSet};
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

fn make_call(
    offset: u32,
    end: u32,
    callee: ValueExpression,
    args: Vec<ValueExpression>,
    bound: bool,
    spread_at: Option<usize>,
) -> ValueCall {
    ValueCall {
        offset,
        end,
        source_callee: "fn".to_owned(),
        context: None,
        callee,
        arguments: Arc::new(args),
        last_argument_literal: false,
        bound,
        spread_at,
        once: false,
        repeated: false,
    }
}

fn make_site(offset: u32, target: ResolvedCallTarget, alternatives: Vec<ResolvedCallSite>) -> ResolvedCallSite {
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
fn effective_arguments_handles_cycles_non_bound_calls_spreads_and_imported_call_results() {
    let caller = PathBuf::from("/repo/src/a.ts");
    let target = PathBuf::from("/repo/src/b.ts");

    let mut target_facts = TsFileFacts::default();
    target_facts.exported_bindings.push(ExportedBinding {
        exported: "boundFn".to_owned(),
        local: "boundFn".to_owned(),
        specifier: None,
    });
    target_facts.value_flow.bindings.push(ValueBinding {
        scope: 0,
        name: "boundFn".to_owned(),
        owner: None,
        declared_at: 0,
        repeated: false,
        mutation_contexts: FxHashSet::default(),
        value: ValueExpression::Call(1, 5),
        immutable: true,
        invalidated_at: None,
    });

    let mut caller_facts = TsFileFacts::default();
    caller_facts.imported_bindings.push(ImportedBinding {
        local: "boundFn".to_owned(),
        imported: "boundFn".to_owned(),
        specifier: "./b".to_owned(),
        kind: ImportedBindingKind::Named,
        is_type_only: false,
    });
    caller_facts.imported_bindings.push(ImportedBinding {
        local: "missingTarget".to_owned(),
        imported: "missingTarget".to_owned(),
        specifier: "./missing".to_owned(),
        kind: ImportedBindingKind::Named,
        is_type_only: false,
    });

    let mut facts = CheckFactMap::default();
    facts
        .ts
        .insert(caller.clone(), Arc::new(CheckFileFacts { ts: Arc::new(caller_facts), ..Default::default() }));
    facts
        .ts
        .insert(target.clone(), Arc::new(CheckFileFacts { ts: Arc::new(target_facts), ..Default::default() }));

    let mut graph = from_typed_maps(PathBuf::from("/repo"), FxHashMap::default(), FxHashMap::default());
    let mut targets = FxHashMap::default();
    targets.insert("./b".to_owned(), ImportTarget::File(target.clone()));
    targets.insert("./missing".to_owned(), ImportTarget::File(PathBuf::from("/repo/src/missing.ts")));
    graph.import_targets.insert(caller.clone(), targets);

    let mut bindings: FxHashMap<(usize, &str), &ValueExpression> = FxHashMap::default();
    let cycle_b = named(1, "cycB");
    let cycle_a = named(1, "cycA");
    bindings.insert((1, "cycA"), &cycle_b);
    bindings.insert((1, "cycB"), &cycle_a);

    let mut calls_by_span: FxHashMap<(u32, u32), &ValueCall> = FxHashMap::default();
    let non_bound = make_call(10, 20, named(0, "mk"), vec![], false, None);
    let bound_spread = make_call(20, 30, named(0, "h"), vec![named(0, "x")], true, Some(0));
    let bound_ok = make_call(30, 40, named(0, "h"), vec![named(0, "pool")], true, None);
    calls_by_span.insert((10, 20), &non_bound);
    calls_by_span.insert((20, 30), &bound_spread);
    calls_by_span.insert((30, 40), &bound_ok);

    // Alias cycle stops cleanly.
    let call_cycle = make_call(1, 2, named(1, "cycA"), vec![named(0, "a")], false, None);
    let (args, spread) = effective_arguments(&caller, &call_cycle, &calls_by_span, &bindings, &graph, &facts);
    assert_eq!(args.len(), 1);
    assert_eq!(spread, None);

    // Imported call result marks prefix unknown.
    let call_imp = make_call(2, 3, named(0, "boundFn"), vec![named(0, "a")], false, None);
    assert_eq!(
        effective_arguments(&caller, &call_imp, &calls_by_span, &bindings, &graph, &facts),
        (vec![], Some(0))
    );

    // Imported target missing facts and caller missing facts both return false safely.
    let call_miss = make_call(3, 4, named(0, "missingTarget"), vec![], false, None);
    assert_eq!(
        effective_arguments(&caller, &call_miss, &calls_by_span, &bindings, &graph, &facts),
        (vec![], None)
    );
    let other_file = PathBuf::from("/repo/src/unindexed.ts");
    assert_eq!(
        effective_arguments(&other_file, &call_miss, &calls_by_span, &bindings, &graph, &facts),
        (vec![], None)
    );

    // Missing inner call span and non-bound inner call mark prefix unknown.
    let call_missing_span = make_call(4, 5, ValueExpression::Call(99, 100), vec![], false, None);
    assert_eq!(
        effective_arguments(&caller, &call_missing_span, &calls_by_span, &bindings, &graph, &facts),
        (vec![], Some(0))
    );
    let call_non_bound = make_call(5, 6, ValueExpression::Call(10, 20), vec![], false, None);
    assert_eq!(
        effective_arguments(&caller, &call_non_bound, &calls_by_span, &bindings, &graph, &facts),
        (vec![], Some(0))
    );

    // Bound layer with spread stops at spread; bound layer without spread preserves outer spread.
    let call_bound_spread = make_call(6, 7, ValueExpression::Call(20, 30), vec![named(0, "y")], false, None);
    assert_eq!(
        effective_arguments(&caller, &call_bound_spread, &calls_by_span, &bindings, &graph, &facts),
        (vec![], Some(0))
    );
    let call_bound_outer_spread = make_call(7, 8, ValueExpression::Call(30, 40), vec![named(0, "y")], false, Some(0));
    let (args, spread) =
        effective_arguments(&caller, &call_bound_outer_spread, &calls_by_span, &bindings, &graph, &facts);
    assert_eq!(args.len(), 2);
    assert_eq!(spread, Some(1));
}

#[test]
fn project_call_sites_handles_deferred_alternatives_and_callable_lookup_fallback() {
    let caller = PathBuf::from("/repo/src/a.ts");
    let target = PathBuf::from("/repo/src/b.ts");
    let missing = PathBuf::from("/repo/src/missing.ts");

    let mut target_facts = TsFileFacts::default();
    target_facts.callable_bindings.push((0, "helper".to_owned(), CallableId(7)));

    let mut facts = CheckFactMap::default();
    facts
        .ts
        .insert(target.clone(), Arc::new(CheckFileFacts { ts: Arc::new(target_facts), ..Default::default() }));

    let mut path_to_id = FxHashMap::default();
    path_to_id.insert(caller.clone(), FileId(0));
    path_to_id.insert(target.clone(), FileId(1));

    let mut flow = ValueFlowFacts::default();
    flow.deferred_calls.insert(10);
    flow.calls.push(make_call(10, 15, named(0, "deferred"), vec![], false, None));
    flow.calls.push(make_call(20, 25, named(0, "alt"), vec![], false, None));
    flow.calls.push(make_call(30, 35, named(0, "modFn"), vec![], false, None));
    flow.calls.push(make_call(40, 45, named(0, "repoMissFile"), vec![], false, None));
    flow.calls.push(make_call(50, 55, named(0, "repoMissScope"), vec![], false, None));
    flow.calls.push(make_call(60, 65, named(0, "repoHit"), vec![], false, None));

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
            ResolvedCallTarget::RepositoryFunction { file: missing, scope: "x".to_owned() },
            vec![],
        ),
        make_site(
            50,
            ResolvedCallTarget::RepositoryFunction { file: target.clone(), scope: "missing".to_owned() },
            vec![],
        ),
        make_site(
            60,
            ResolvedCallTarget::RepositoryFunction { file: target.clone(), scope: "helper".to_owned() },
            vec![],
        ),
    ];

    let graph = from_typed_maps(PathBuf::from("/repo"), FxHashMap::default(), FxHashMap::default());
    let projected = project_call_sites(&caller, &sites, &flow, &graph, &path_to_id, &facts);
    assert_eq!(projected.len(), 5);
    assert_eq!(projected[0].target, CallTarget::Unknown);
    assert!(matches!(
        projected[1].target,
        CallTarget::RepoCallable { callee: CallableKey { file: FileId(1), callable_id: 7 }, .. }
    ));
    assert_eq!(projected[2].target, CallTarget::Unknown);
    assert_eq!(projected[3].target, CallTarget::Unknown);
    assert!(matches!(
        projected[4].target,
        CallTarget::RepoCallable { callee: CallableKey { file: FileId(1), callable_id: 7 }, .. }
    ));
    assert!(matches!(projected[0].callee_expr, ArgExpr::Local { .. }));
}
