use super::{error, report, repository};
use serde_json::json;

#[test]
fn rest_destructured_and_namespace_alias_exports_are_accepted() {
    let fixture = repository();
    let root = fixture.path();
    for target in [
        "src/rest_and_alias.ts#rest",
        "src/rest_and_alias.ts#others",
        "src/rest_and_alias.ts#A",
    ] {
        let out = report(root, &["dependents", target, "--json"]);
        assert_eq!(out["files"], json!([]), "{target}");
    }
    assert_eq!(
        error(root, &["dependents", "src/rest_and_alias.ts#nope"]),
        "error: src/rest_and_alias.ts exports no `nope`"
    );
}
