use super::*;
use crate::call_graph::tests::{TestCallCandidate, TestCallSite, TestCallTarget, TestKnownTarget};
use no_mistakes_ts_facts::extract::InvocationKind;
use std::path::PathBuf;

fn site(target: TestCallTarget, alternatives: Vec<TestCallSite>) -> TestCallSite {
    TestCallSite {
        file: PathBuf::from("/repo/src/caller.ts"),
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "invoke".into(),
        target,
        alternatives,
        returned_from: Vec::new(),
        typed_from: Vec::new(),
        returned_member_from: Vec::new(),
        symbol_node: None,
    }
}

fn global(name: &str) -> TestCallSite {
    site(TestCallTarget::Global { name: name.into() }, Vec::new())
}

#[test]
fn global_callback_is_found_directly_and_through_alternatives() {
    assert!(any_global_callback(&global("Array.from")));
    assert!(!any_global_callback(&global("parseInt")));
    assert!(!any_global_callback(&site(
        TestCallTarget::Unknown,
        Vec::new()
    )));
    let ambiguous = site(
        TestCallTarget::Unknown,
        vec![global("parseInt"), global("Array.from")],
    );
    assert!(any_global_callback(&ambiguous));
    let plain = site(TestCallTarget::Unknown, vec![global("parseInt")]);
    assert!(!any_global_callback(&plain));
    let alt_known = site(
        TestCallTarget::Alternatives {
            known: vec![TestCallCandidate {
                target: TestKnownTarget::Global {
                    name: "Array.from".into(),
                },
                symbol_node: None,
            }],
            has_unknown: false,
        },
        Vec::new(),
    );
    assert!(any_global_callback(&alt_known));
}
