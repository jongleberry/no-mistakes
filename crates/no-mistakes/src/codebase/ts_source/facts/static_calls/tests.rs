use super::super::{TsFactContext, TsFactPlan};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use std::path::PathBuf;

#[test]
fn a_handed_node_table_is_reused_and_one_without_nodes_is_rebuilt() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/static-call-properties/fixture/src/nested.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = Allocator::default();
    let program = Parser::new(&allocator, &source, SourceType::ts())
        .parse()
        .program;
    let plan = TsFactPlan {
        static_calls: true,
        ..Default::default()
    };
    let context = TsFactContext {
        static_call_files: std::sync::Arc::new([path.clone()].into_iter().collect()),
        ..Default::default()
    };

    let mut rows = Vec::new();
    for (nodes, builds) in [(Some(true), 0), (Some(false), 1), (None, 1)] {
        let handed = nodes.map(|nodes| {
            SemanticBuilder::new()
                .with_build_nodes(nodes)
                .build(&program)
        });
        let observer = crate::diagnostics::InvocationObserver::new(true);
        let found = crate::diagnostics::with_observer(Some(observer.clone()), || {
            super::for_plan(plan, &context, &path, &program, handed.as_ref()).unwrap()
        });
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("ts_facts.static_call_semantic_builds")
                .copied()
                .unwrap_or_default(),
            builds,
            "handed a table with nodes: {nodes:?}"
        );
        rows.push(found.len());
    }

    assert!(rows[0] > 0);
    assert!(rows.iter().all(|found| *found == rows[0]), "{rows:?}");
}
