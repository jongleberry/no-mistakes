use super::local_targets;
use crate::call_graph::tests::{
    TestCallCandidate, TestCallSite, TestCallTarget, TestKnownTarget, TestSymbolNode,
};
use no_mistakes_ts_facts::extract::CallableId;
use std::path::PathBuf;

#[test]
fn returns_each_same_file_callable_at_a_known_alternative_site() {
    let file = PathBuf::from("/repo/src/local-helpers.ts");
    let other_file = PathBuf::from("/repo/src/other.ts");
    let candidates = vec![
        TestCallCandidate {
            target: TestKnownTarget::RepositoryFunction {
                file: file.clone(),
                scope: "queueReceipt".into(),
            },
            symbol_node: Some(TestSymbolNode {
                file: file.clone(),
                scope: "queueReceipt".into(),
                callable_id: Some(CallableId(1)),
            }),
        },
        TestCallCandidate {
            target: TestKnownTarget::RepositoryFunction {
                file: file.clone(),
                scope: "receiptLabel".into(),
            },
            symbol_node: Some(TestSymbolNode {
                file: file.clone(),
                scope: "receiptLabel".into(),
                callable_id: Some(CallableId(2)),
            }),
        },
        TestCallCandidate {
            target: TestKnownTarget::RepositoryFunction {
                file: other_file.clone(),
                scope: "external".into(),
            },
            symbol_node: Some(TestSymbolNode {
                file: other_file,
                scope: "external".into(),
                callable_id: Some(CallableId(3)),
            }),
        },
    ];
    let mut site = TestCallSite::simple(
        file.clone(),
        10,
        100,
        "helper",
        TestCallTarget::Alternatives {
            known: candidates,
            has_unknown: false,
        },
    );
    site.alternatives.push(TestCallSite {
        symbol_node: Some(TestSymbolNode {
            file: file.clone(),
            scope: "altHelper".into(),
            callable_id: Some(CallableId(4)),
        }),
        ..TestCallSite::simple(
            file.clone(),
            10,
            100,
            "helper",
            TestCallTarget::RepositoryFunction {
                file: file.clone(),
                scope: "altHelper".into(),
            },
        )
    });
    let mut actual = local_targets(&file, &site);
    actual.sort_unstable();
    assert_eq!(actual, [CallableId(1), CallableId(2), CallableId(4)]);
}
