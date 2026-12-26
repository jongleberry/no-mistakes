use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn query(args: &[&str]) -> Value {
    let root = fixture("dart-visibility");
    let mut args = args.to_vec();
    args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn edges(direction: &str, path: &str) -> Value {
    let report = query(&[direction, path, "--depth", "1"]);
    assert_eq!(report["diagnostics"], json!([]), "{report}");
    let mut edges = serde_json::Map::new();
    for file in report["files"].as_array().unwrap() {
        edges.insert(
            file["path"].as_str().unwrap().to_owned(),
            file["via"].clone(),
        );
    }
    Value::Object(edges)
}

#[test]
fn dart_relative_and_package_imports_reach_only_the_visible_store() {
    assert_eq!(
        edges("dependencies", "orders/lib/run.dart"),
        json!({
            "orders/lib/store.dart": ["dart-import", "dart-ref"]
        })
    );
    assert_eq!(edges("dependencies", "orders/lib/external.dart"), json!({}));
    assert_eq!(
        edges("dependencies", "orders/lib/alias.dart"),
        json!({
            "mailer/lib/store.dart": ["dart-import"],
            "orders/lib/store.dart": ["dart-import", "dart-ref"]
        })
    );
    assert_eq!(
        edges("dependents", "mailer/lib/store.dart"),
        json!({
            "orders/lib/alias.dart": ["dart-import"],
            "orders/lib/filters.dart": ["dart-import", "dart-ref"],
            "orders/lib/send.dart": ["dart-import", "dart-ref"],
            "orders/lib/shadow.dart": ["dart-import"]
        })
    );
    let calls = query(&["call-sites", "mailer/lib/store.dart", "Store"]);
    let files: Vec<_> = calls["callSites"]
        .as_array()
        .unwrap()
        .iter()
        .map(|site| site["file"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["orders/lib/filters.dart", "orders/lib/send.dart"]);
}

#[test]
fn dart_parts_share_their_library_imports_and_only_follow_public_exports() {
    assert_eq!(
        edges("dependencies", "orders/lib/charge.dart"),
        json!({
            "orders/lib/checkout.dart": ["dart-import"],
            "orders/lib/receipt.dart": ["dart-ref"],
            "shared/lib/src/money.dart": ["dart-ref"]
        })
    );
    assert_eq!(
        edges("dependencies", "orders/lib/checkout.dart"),
        json!({
            "orders/lib/charge.dart": ["dart-import"],
            "orders/lib/receipt.dart": ["dart-import", "dart-ref"],
            "orders/lib/store.dart": ["dart-import", "dart-ref"],
            "shared/lib/shared.dart": ["dart-import"],
            "shared/lib/src/money.dart": ["dart-ref"]
        })
    );
    assert_eq!(
        edges("dependents", "shared/lib/src/money.dart"),
        json!({
            "orders/lib/charge.dart": ["dart-ref"],
            "orders/lib/checkout.dart": ["dart-ref"],
            "shared/lib/public.dart": ["dart-import"]
        })
    );
}

#[test]
fn dart_test_helpers_are_relative_to_the_importing_test() {
    assert_eq!(
        edges("dependencies", "orders/test/pay_test.dart"),
        json!({
            "orders/test/helpers.dart": ["dart-import"]
        })
    );
    let root = fixture("dart-visibility");
    let output = run(&[
        "tests",
        "plan",
        "dart",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "mailer/test/helpers.dart",
        "--format",
        "paths",
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stdout(&output).trim(), "mailer/test/send_test.dart");
}
