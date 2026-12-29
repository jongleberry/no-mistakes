use super::super::saved_fixture;
use super::{check, fixture, invoke};
use std::fs;

#[test]
fn complexity_transfer_requires_a_unique_current_pair() {
    let workspace = saved_fixture::materialize_path(&fixture("complexity-transfer"));
    let root = workspace.path();
    assert_eq!(check(root, &["--write-baseline"]).0, 0);
    let path = root.join(".baseline.jsonl");
    let before = fs::read(&path).unwrap();
    let original = root.join("original.js");
    let moved = root.join("moved.js");
    fs::copy(&original, &moved).unwrap();
    let (status, copy) = check(root, &[]);
    assert_eq!(status, 1);
    assert!(copy["baselineRatchet"].get("complexityMoves").is_none());

    fs::copy(root.join("other.txt"), &original).unwrap();
    let (status, split) = check(root, &[]);
    assert_eq!(status, 1);
    let report = &split["baselineRatchet"];
    let movement = &report["complexityMoves"][0];
    assert_eq!(movement["sources"], serde_json::json!(["original.js"]));
    assert_eq!(movement["candidates"][0]["file"], "moved.js");
    let id = movement["transferId"].as_str().unwrap();
    let args = ["--write-baseline", "--transfer", id];
    let human = invoke(root, "human", &[]);
    assert!(String::from_utf8(human.stdout).unwrap().contains(id));

    let third = root.join("second.js");
    fs::copy(&moved, &third).unwrap();
    let (_, ambiguous) = check(root, &[]);
    let group = &ambiguous["baselineRatchet"]["complexityMoves"][0];
    assert_eq!(
        group["candidates"],
        serde_json::json!([{"file":"moved.js","line":1},{"file":"second.js","line":1}])
    );
    assert!(group.get("transferId").is_none());
    insta::assert_snapshot!(
        "complexity_transfer",
        serde_json::to_string_pretty(&[movement, group]).unwrap()
    );
    assert!(!invoke(root, "json", &args).status.success());
    assert_eq!(fs::read(&path).unwrap(), before);

    fs::remove_file(&third).unwrap();
    let (status, written) = check(root, &args);
    assert_eq!(status, 0, "{written}");
    assert_eq!(written["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(check(root, &[]).0, 0);
    assert!(!invoke(root, "json", &args).status.success());
}

#[test]
fn complexity_transfer_go_rename_preserves_unrelated_stale_allowances() {
    let workspace = saved_fixture::materialize_path(&fixture("complexity-transfer"));
    let root = workspace.path();
    fs::copy(root.join("price.txt"), root.join("old.go")).unwrap();
    assert_eq!(check(root, &["--write-baseline"]).0, 0);
    fs::rename(root.join("old.go"), root.join("new.go")).unwrap();
    fs::remove_file(root.join("original.js")).unwrap();
    let (_, before) = check(root, &[]);
    let id = before["baselineRatchet"]["complexityMoves"][0]["transferId"]
        .as_str()
        .unwrap();
    let (status, after) = check(root, &["--write-baseline", "--transfer", id]);
    assert_eq!(status, 1);
    assert_eq!(after["baselineRatchet"]["baselined"][0]["file"], "new.go");
    assert_eq!(
        check(root, &[]).1["baselineRatchet"]["stale"][0]["file"],
        "original.js"
    );
}

#[test]
fn complexity_transfer_keeps_named_formatting_and_rejects_two_sources() {
    let workspace = saved_fixture::materialize_path(&fixture("complexity-transfer"));
    let root = workspace.path();
    let first = root.join("original.js");
    let second = root.join("second.js");
    fs::copy(root.join("arrow.txt"), &first).unwrap();
    fs::copy(&first, &second).unwrap();
    assert_eq!(check(root, &["--write-baseline"]).0, 0);
    fs::copy(root.join("formatted.txt"), &first).unwrap();
    assert_eq!(check(root, &[]).0, 0);
    fs::rename(first, root.join("moved.js")).unwrap();
    fs::remove_file(second).unwrap();
    let (status, report) = check(root, &[]);
    assert_eq!(status, 1);
    let group = &report["baselineRatchet"]["complexityMoves"][0];
    assert_eq!(
        group["sources"],
        serde_json::json!(["original.js", "second.js"])
    );
    assert!(group.get("transferId").is_none());
}
