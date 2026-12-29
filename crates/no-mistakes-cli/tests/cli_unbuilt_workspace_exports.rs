use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

const MONEY: &str = "packages/money/src/index.ts";

/// Exit code, file under `packages/shop/src`, and each import's kind and target.
type Case<'a> = (i32, &'a str, &'a [(&'a str, &'a str)]);

fn report(code: i32, args: &[&str]) -> Value {
    let root = fixture("workspace-unbuilt-exports");
    let mut full = vec!["--lock-timeout", "0"];
    full.extend_from_slice(args);
    full.extend_from_slice(&["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn resolved(code: i32, file: &str) -> Vec<(String, String)> {
    let path = format!("packages/shop/src/{file}");
    report(code, &["resolve-check", &path])["imports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let target = row.get("resolved").unwrap_or(&row["status"]);
            (
                row["kind"].as_str().unwrap().to_string(),
                target.as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn each_load_kind_uses_the_source_entry_until_its_target_is_built() {
    let money = MONEY;
    let nested = "packages/nested/src/index.ts";
    let cases: [Case<'_>; 15] = [
        (0, "value.ts", &[("static", money)]),
        (0, "types.ts", &[("type", money)]),
        (0, "inline.ts", &[("static", money), ("type", money)]),
        (0, "reexport.ts", &[("type", money)]),
        (0, "legacy.cjs", &[("require", money)]),
        (0, "located.cjs", &[("require-resolve", money)]),
        (0, "nested.ts", &[("type", nested)]),
        (0, "nested.cjs", &[("require", nested)]),
        (0, "live.ts", &[("type", "packages/live/src/index.ts")]),
        // A target that exists stays the target of its own load kind.
        (
            0,
            "built.ts",
            &[
                ("static", "packages/built/lib/index.mjs"),
                ("type", "packages/built/lib/index.d.ts"),
            ],
        ),
        (
            0,
            "built.cjs",
            &[("require", "packages/built/lib/index.cjs")],
        ),
        // The JavaScript `import` target exists, so the `require` target is broken.
        (0, "broken.ts", &[("static", "packages/broken/index.mjs")]),
        (1, "broken.cjs", &[("require", "unresolved")]),
        // Without a source entry there is nothing to fall back to.
        (1, "absent.ts", &[("type", "unresolved")]),
        (1, "absent.cjs", &[("require", "unresolved")]),
    ];
    for (code, file, expected) in cases {
        let expected: Vec<_> = expected
            .iter()
            .map(|(kind, target)| (kind.to_string(), target.to_string()))
            .collect();
        assert_eq!(resolved(code, file), expected, "{file}");
    }
}

#[test]
fn a_source_change_reaches_every_importer_of_an_unbuilt_package() {
    let plan = report(
        0,
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            MONEY,
        ],
    );
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert_eq!(
        selected,
        [
            "packages/shop/test/inline.test.ts",
            "packages/shop/test/legacy.test.ts",
            "packages/shop/test/types.test.ts",
            "packages/shop/test/value.test.ts",
        ]
    );

    let dependents = report(0, &["dependents", MONEY]);
    let direct: Vec<_> = dependents["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|file| file["depth"] == 1 && file["path"] != "packages/shop/package.json")
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        direct,
        [
            "packages/shop/src/inline.ts",
            "packages/shop/src/legacy.cjs",
            "packages/shop/src/located.cjs",
            "packages/shop/src/reexport.ts",
            "packages/shop/src/types.ts",
            "packages/shop/src/value.ts",
        ]
    );

    let dead = report(0, &["dead-exports", MONEY]);
    assert_eq!(dead["anyDead"], json!(false), "{dead}");
}
