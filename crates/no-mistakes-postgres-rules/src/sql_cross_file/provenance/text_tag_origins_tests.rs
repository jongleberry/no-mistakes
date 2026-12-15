use super::*;
use crate::sql_cross_file::fixtures::collect_ts_facts;
use crate::sql_cross_file::fixtures::DepGraph;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};
use crate::sql_cross_file::is_text_tag;
use crate::sql_cross_file::provenance::text_tag::arguments;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::PathBuf;
use std::sync::Arc;

fn prepared() -> (CheckFactMap, PathBuf) {
    let file = normalize_path(
        &crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("issue-3073-text-origins/src/callers.ts"),
    );
    let files = vec![file.clone(), file.with_file_name("external.ts")];
    let collected = collect_ts_facts(&files);
    let facts = CheckFactMap {
        files: files.clone(),
        ts: files
            .into_iter()
            .map(|file| {
                let ts = collected.get(&file).unwrap();
                assert!(ts.parse_error.is_none(), "{:?}", ts.parse_error);
                (
                    file,
                    CheckFileFacts {
                        ts: Arc::new(ts.clone()),
                        ..Default::default()
                    }
                    .into(),
                )
            })
            .collect(),
    };
    (facts, file)
}

fn tags() -> [TrustedSqlTag; 1] {
    [TrustedSqlTag {
        module: "@example/sql".into(),
        name: "sql".into(),
    }]
}

#[test]
fn caller_origins_preserve_nullable_awaited_and_projected_scalar_values() {
    let (facts, file) = prepared();

    let graph = DepGraph::fixture(&facts);
    assert!(super::super::caller_index(&graph, &file, &Default::default()).is_empty());
    let tags = tags();
    let bindings = Bindings::new(&facts)
        .with_graph(&graph)
        .with_trusted_tags(&tags);
    let flow = &facts.get_ts_facts(&file).unwrap().value_flow;
    for (name, expected) in [
        ("nullableCallerSlot", true),
        ("awaitedCallerSlot", true),
        ("nullishCallerSlot", true),
        ("memberCallerSlot", true),
        ("arrayMemberCallerSlot", true),
        ("containerCallerSlot", false),
        ("undefinedBindSlot", true),
        ("awaitedBindSlot", true),
        ("nullishBindSlot", true),
        ("defaultProjectionSlot", false),
    ] {
        let binding = flow
            .bindings
            .iter()
            .find(|binding| binding.name == name)
            .unwrap();
        let ValueExpression::Call(start, end) = binding.value else {
            panic!("tag {name}");
        };
        let tag = flow
            .calls
            .iter()
            .find(|call| (call.offset, call.end) == (start, end))
            .unwrap();
        assert_eq!(
            is_text_tag(&bindings, &file, tag, &tags),
            expected,
            "{name}"
        );
    }
}

include!("text_tag_origins_boundary_tests.rs");
