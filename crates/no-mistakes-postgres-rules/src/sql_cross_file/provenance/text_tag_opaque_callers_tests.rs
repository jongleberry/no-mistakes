use super::*;
use crate::sql_cross_file::fixtures::collect_ts_facts;
use crate::sql_cross_file::fixtures::DepGraph;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::sync::Arc;

#[test]
fn caller_origins_reject_opaque_unknowns_and_retain_literal_scalar_paths() {
    let root = normalize_path(
        &crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("issue-3073-fragments"),
    );
    let file = root.join("src/text-opaque-callers.ts");
    let prepared = collect_ts_facts(std::slice::from_ref(&file));
    let ts = prepared.get(&file).unwrap();
    assert!(ts.parse_error.is_none(), "{:?}", ts.parse_error);
    let facts = CheckFactMap {
        files: vec![file.clone()],
        ts: [(
            file.clone(),
            CheckFileFacts {
                ts: Arc::new(ts.clone()),
                ..Default::default()
            }
            .into(),
        )]
        .into_iter()
        .collect(),
    };
    let graph = DepGraph::fixture(&facts);
    let tags = [TrustedSqlTag {
        module: "@example/sql".into(),
        name: "sql".into(),
    }];
    let bindings = Bindings::new(&facts)
        .with_trusted_tags(&tags)
        .with_graph(&graph);
    let flow = &ts.value_flow;
    for (name, expected) in [
        ("opaqueOptionalSlot", false),
        ("opaqueFactorySlot", false),
        ("opaqueAliasSlot", false),
        ("opaqueObjectSlot", false),
        ("opaqueMixedSlot", false),
        ("opaqueDuplicateSlot", false),
        ("opaqueSpreadObjectSlot", false),
        ("opaqueComputedObjectSlot", false),
        ("opaquePrototypeSlot", false),
        ("opaqueAccessorSlot", false),
        ("literalActualSlot", true),
        ("literalAliasActualSlot", true),
        ("literalObjectActualSlot", true),
        ("literalArrayActualSlot", true),
        ("literalConditionalActualSlot", true),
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
    let origins = flow
        .tagged_templates
        .values()
        .next()
        .unwrap()
        .origins
        .as_ref()
        .unwrap();
    assert!(flow
        .tagged_templates
        .values()
        .all(|info| Arc::ptr_eq(origins, info.origins.as_ref().unwrap())));
}
