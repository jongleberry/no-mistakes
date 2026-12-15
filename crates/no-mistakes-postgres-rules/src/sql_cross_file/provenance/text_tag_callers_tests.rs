use super::*;
use crate::sql_cross_file::fixtures::DepGraph;
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};

use crate::sql_cross_file::fixtures::collect_ts_facts;
use std::sync::Arc;

#[test]
fn configured_text_slots_reject_known_raw_callers_and_preserve_ordinary_data() {
    let root = no_mistakes_ts_facts::path_norm::normalize_path(
        &crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier")
            .join("issue-3073-fragments"),
    );
    let file = root.join("src/text-callers.ts");
    let prepared = collect_ts_facts(std::slice::from_ref(&file));
    let ts = prepared.get(&file).unwrap();
    assert!(ts.parse_error.is_none());
    let mut facts = CheckFactMap {
        files: vec![file.clone()],
        ..Default::default()
    };
    facts.ts.insert(
        file.clone(),
        CheckFileFacts {
            ts: Arc::new(ts.clone()),
            ..Default::default()
        }
        .into(),
    );
    let graph = DepGraph::fixture(&facts);
    let tags = [TrustedSqlTag {
        module: "@example/sql".into(),
        name: "sql".into(),
    }];
    let bindings = Bindings::new(&facts)
        .with_graph(&graph)
        .with_trusted_tags(&tags);
    let flow = &ts.value_flow;
    let tagged = |name| {
        let binding = flow
            .bindings
            .iter()
            .find(|binding| binding.name == name)
            .unwrap();
        let ValueExpression::Call(start, end) = binding.value else {
            panic!("tagged slot");
        };
        flow.calls
            .iter()
            .find(|call| (call.offset, call.end) == (start, end))
            .unwrap()
    };
    for (name, expected) in [
        ("directCallerSlot", false),
        ("aliasCallerSlot", false),
        ("chainCallerSlot", false),
        ("objectCallerSlot", false),
        ("defaultCallerSlot", false),
        ("optionalCallerSlot", false),
        ("mutableCallerSlot", false),
        ("writtenParameterSlot", false),
        ("recursiveCallerSlot", false),
        ("directSpreadSlot", false),
        ("forwardedSpreadSlot", false),
        ("laterSpreadSlot", false),
        ("ordinaryCallerSlot", true),
        ("ordinaryMemberSlot", true),
        ("ordinaryDiamondSlot", true),
        ("fixedPrefixSlot", true),
    ] {
        assert_eq!(
            is_text_tag(&bindings, &file, tagged(name), &tags),
            expected,
            "{name}"
        );
    }
    let mut state = ProofState::default();
    assert!(text_tag(
        &bindings,
        &file,
        tagged("ordinaryDiamondSlot"),
        &tags,
        &mut state
    ));
    assert_eq!(state.callers.done.len(), 4);
}
