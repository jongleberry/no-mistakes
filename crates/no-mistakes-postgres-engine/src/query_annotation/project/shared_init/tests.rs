use super::super::shared_init;
use super::executor_scan;
use crate::fx::{FxHashMap, FxHashSet};
use crate::query_annotation::evaluate::module_cache::shared::{
    CachedModule, SharedEntry, SharedInit,
};
use crate::query_annotation::evaluate::{File, Scope, Value};
use crate::query_annotation::module_ids::ModuleIds;
use crate::query_annotation::modules::Module;
use crate::query_annotation::project::evaluator;
use crate::query_annotation::{Expr, Function, QueryAnnotationFileFacts, Step};
use no_mistakes_ts_facts::extract::ImportFacts as TsFileFacts;
use no_mistakes_ts_facts::extract::{ExtractedImport, ImportKind};
use std::path::PathBuf;
use std::sync::Arc;

fn make_file<'a>(
    facts: &'a QueryAnnotationFileFacts,
    imports: Vec<&str>,
    ids: &Arc<ModuleIds>,
) -> File<'a> {
    let ts = Arc::new(TsFileFacts {
        imports: imports
            .into_iter()
            .map(|specifier| ExtractedImport {
                specifier: specifier.to_string(),
                kind: ImportKind::Static,
                line: 1,
                function_scope: None,
                function_scope_id: None,
                side_effect_only: false,
                re_export: false,
                runtime_reachable: false,
                mixed_type_and_value: false,
                computed: false,
            })
            .collect(),
        ..Default::default()
    });
    File {
        facts,
        module: Arc::new(Module::new(ts).with_module_ids(Arc::clone(ids))),
        executors: FxHashSet::default(),
    }
}

#[test]
fn discover_handles_precise_records_and_cycles() {
    let [r1, r2, a, b, c] = ["r1.mts", "r2.mts", "a.mts", "b.mts", "c.mts"].map(PathBuf::from);
    let ids = Arc::new(ModuleIds::new([&r1, &r2, &a, &b, &c].into_iter().cloned()));
    let precise = QueryAnnotationFileFacts {
        precise_records: true,
        ..Default::default()
    };
    let mut files = FxHashMap::default();
    files.insert(r1.clone(), make_file(&precise, vec!["./c.mts"], &ids));
    files.insert(r2.clone(), make_file(&precise, vec!["./c.mts"], &ids));
    files.insert(a.clone(), make_file(&precise, vec!["./b.mts"], &ids));
    files.insert(b.clone(), make_file(&precise, vec!["./a.mts"], &ids));
    files.insert(c.clone(), make_file(&precise, vec!["./a.mts"], &ids));
    let targets = FxHashMap::from_iter([
        ("./a.mts", a.clone()),
        ("./b.mts", b.clone()),
        ("./c.mts", c.clone()),
    ]);
    let resolve = |specifier: &str, _: &std::path::Path| targets.get(specifier).cloned();
    let graph = shared_init::candidates::discover(&files, &[r1, r2], &ids, &resolve);
    assert!(graph.cyclic.contains(&ids.id(&a)));
    assert!(graph.cyclic.contains(&ids.id(&b)));
    assert!(graph.cyclic.contains(&ids.id(&c)));
}

#[test]
fn purity_check_accepts_pure_local_scalar_call_and_rejects_impure_constructs() {
    let path = PathBuf::from("m.mts");
    let ids = Arc::new(ModuleIds::new([path.clone()]));
    let resolve = |_: &str, _: &std::path::Path| None;
    let mut globals = std::collections::BTreeMap::new();
    globals.insert(
        "pure_fn".to_string(),
        Expr::Function(Arc::new(Function {
            start: 0,
            params: vec!["x".into()],
            body: vec![
                Step::Reserve(vec!["y".into()]),
                Step::Bind(
                    "y".into(),
                    Expr::Template(vec![Expr::Name("x".into()), Expr::Text("!".into())]),
                ),
                Step::Return(Expr::Binary(
                    "+".into(),
                    Box::new(Expr::Name("y".into())),
                    Box::new(Expr::Text(".".into())),
                )),
            ],
            supported: true,
            asynchronous: false,
            arrow: false,
            self_name: None,
            append_callback: None,
        })),
    );
    globals.insert(
        "stateful".to_string(),
        Expr::Function(Arc::new(Function {
            start: 10,
            params: Vec::new(),
            body: vec![Step::Effect(Expr::Name("arguments".into()))],
            supported: true,
            asynchronous: false,
            arrow: false,
            self_name: None,
            append_callback: None,
        })),
    );
    let pure_facts = QueryAnnotationFileFacts {
        globals: globals.clone(),
        roots: vec![Step::Bind(
            "label".into(),
            Expr::Call {
                callee: Box::new(Expr::Name("pure_fn".into())),
                args: vec![Expr::Text("ok".into())],
                start: 0,
                end: 1,
            },
        )],
        ..Default::default()
    };
    let pure_file = make_file(&pure_facts, Vec::new(), &ids);
    assert!(executor_scan::is_statically_pure_top_level(
        &pure_file, &path, &resolve
    ));

    let unresolved_facts = QueryAnnotationFileFacts {
        precise_records: true,
        ..Default::default()
    };
    let unresolved_file = make_file(&unresolved_facts, vec!["./missing.mts"], &ids);
    assert!(!executor_scan::is_statically_pure_top_level(
        &unresolved_file,
        &path,
        &resolve
    ));

    let impure_facts = QueryAnnotationFileFacts {
        globals,
        roots: vec![Step::Effect(Expr::Call {
            callee: Box::new(Expr::Name("stateful".into())),
            args: Vec::new(),
            start: 2,
            end: 3,
        })],
        ..Default::default()
    };
    let impure_file = make_file(&impure_facts, Vec::new(), &ids);
    assert!(!executor_scan::is_statically_pure_top_level(
        &impure_file,
        &path,
        &resolve
    ));

    let array_facts = QueryAnnotationFileFacts {
        roots: vec![Step::Bind("arr".into(), Expr::Array(vec![Expr::Number(1)]))],
        ..Default::default()
    };
    let array_file = make_file(&array_facts, Vec::new(), &ids);
    assert!(!executor_scan::is_statically_pure_top_level(
        &array_file,
        &path,
        &resolve
    ));
}

include!("capture.inc.rs");

include!("purity.inc.rs");

include!("installation.inc.rs");
