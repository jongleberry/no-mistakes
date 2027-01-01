//! An alias that matches an import and has no file for it. TypeScript goes on to
//! `node_modules` then, so only what nothing provides is missing.

use super::common::{fixture, run};
use serde_json::{json, Value};

/// Exit code, and each specifier with its status and target.
fn check(file: &str) -> (Option<i32>, Vec<(String, String, Value)>) {
    check_in("resolve-check-alias-fallthrough", file)
}

fn check_in(project: &str, file: &str) -> (Option<i32>, Vec<(String, String, Value)>) {
    let root = fixture(project);
    let output = run(&[
        "resolve-check",
        file,
        "--root",
        root.to_str().expect("utf8 root"),
        "--format",
        "json",
    ]);
    let report: Value = serde_json::from_slice(&output.stdout).expect("resolve-check JSON");
    let text = |value: &Value| value.as_str().expect("text").to_owned();
    let rows = report["imports"].as_array().expect("imports").iter();
    let rows = rows.map(|row| {
        let target = row["resolved"].clone();
        (text(&row["specifier"]), text(&row["status"]), target)
    });
    (output.status.code(), rows.collect())
}

fn row(specifier: &str, status: &str, target: Value) -> (String, String, Value) {
    (specifier.to_owned(), status.to_owned(), target)
}

#[test]
fn an_import_that_a_package_or_the_runtime_provides_is_not_missing() {
    let external = |specifier| row(specifier, "external", Value::Null);
    let (code, rows) = check("src/correct.ts");
    assert_eq!(
        rows,
        [
            external("paint-kit"),
            external("paint-kit/brushes"),
            external("paint-kit/tools/roller"),
            external("plain-kit/lib/scale"),
            external("plain-kit/lib"),
            external("brush-set"),
            external("brush-set/strokes"),
            external("mapped-kit/tone"),
            // The alias finds only the types, and the package has the code.
            external("legacy-kit"),
            external("star-kit/here"),
            external("star-kit/typed"),
            row(
                "@mural/frames",
                "resolved",
                json!("packages/frames/src/index.ts")
            ),
            external("node:fs"),
            external("path"),
            external("path/posix"),
            external("node:test"),
            external("bun:test"),
            row("shimmed", "resolved", json!("src/shims/shimmed.ts")),
        ]
    );
    assert_eq!(code, Some(0));
}

#[test]
fn only_the_subpath_excluded_by_exports_is_missing() {
    let (code, rows) = check("src/unjudged.ts");
    assert_eq!(rows.len(), 5);
    for (specifier, status, _) in rows {
        let expected = if specifier == "paint-kit/lib/mixer.js" {
            "unresolved"
        } else {
            "external"
        };
        assert_eq!(status, expected, "{specifier}");
    }
    assert_eq!(code, Some(1));
}

#[test]
fn an_import_that_nothing_provides_is_missing() {
    let (code, rows) = check("src/missing.ts");
    let expected = [
        "gone-kit",
        "@parts/gone",
        "./gone",
        "paint-kit/gone",
        "plain-kit/lib/gone",
        "brush-set/gone",
        "@mural/frames/gone",
        "path/gone",
        // A wildcard in `exports` offers both paths, and neither file exists.
        "star-kit/lost",
        "star-kit/raw/here",
    ];
    assert_eq!(
        rows,
        expected.map(|specifier| row(specifier, "unresolved", Value::Null))
    );
    assert_eq!(code, Some(1));
}

#[test]
fn a_deleted_file_of_a_linked_package_is_missing_behind_its_own_alias() {
    let (code, rows) = check_in("resolve-check-linked-package", "apps/web/src/page.ts");
    let button = json!("packages/ui/src/button.ts");
    assert_eq!(
        rows,
        [
            row("@easel/ui/button", "resolved", button),
            row("@easel/ui/deleted", "unresolved", Value::Null),
        ]
    );
    assert_eq!(code, Some(1));
}

#[test]
fn a_declaration_file_answers_an_import_used_only_as_a_type() {
    let shapes = || json!("src/shapes.d.ts");
    let outline = json!("src/parts/outline.d.ts");
    let (code, rows) = check("src/shape-types.ts");
    assert_eq!(
        rows,
        [
            row("./shapes", "resolved", shapes()),
            row("./shapes.d.ts", "resolved", shapes()),
            row("./shapes.js", "resolved", shapes()),
            row("@parts/outline", "resolved", outline.clone()),
        ]
    );
    assert_eq!(code, Some(0));

    // A declaration file has no output, so none of its imports is loaded.
    let (code, rows) = check("src/ambient.d.ts");
    assert_eq!(
        rows,
        [
            row("./shapes", "resolved", shapes()),
            row("@parts/outline", "resolved", outline),
            row("./gone", "unresolved", Value::Null),
        ]
    );
    assert_eq!(code, Some(1));
}

#[test]
fn a_declaration_file_does_not_answer_an_import_that_runs() {
    let (code, rows) = check("src/shape-values.ts");
    let expected = ["./shapes", "@parts/outline", "./shapes.js"];
    assert_eq!(
        rows,
        expected.map(|specifier| row(specifier, "unresolved", Value::Null))
    );
    assert_eq!(code, Some(1));
}

#[test]
fn verbatim_emit_preserves_ordinary_imports_and_respects_overrides() {
    let (code, rows) = check("strict/kept.ts");
    assert_eq!(code, Some(1));
    assert_eq!(rows, [row("./shapes", "unresolved", Value::Null)]);
    for file in ["strict/typed.ts", "strict/erase/erased.ts"] {
        let (code, rows) = check(file);
        assert_eq!(code, Some(0), "{file}");
        assert_eq!(rows[0].1, "resolved", "{file}");
    }
}

#[test]
fn implicit_emit_uses_require_runtime_modules() {
    for (file, count) in [
        ("emit/classic.tsx", 2),
        ("emit/decorated.ts", 1),
        ("emit/namespaced.ts", 1),
        ("emit/native/neutral.ts", 1),
        ("emit/native/paired.ts", 1),
        ("emit/native/conditional.ts", 1),
        ("emit/native/view.tsx", 1),
        ("emit/preserve/view.tsx", 1),
        ("emit/preserve/nullable.ts", 1),
        ("emit/rest.ts", 1),
        ("emit/automatic/pragma.tsx", 2),
    ] {
        let (code, rows) = check(file);
        assert_eq!(code, Some(1), "{file}");
        assert_eq!(rows.len(), count);
        assert!(rows.iter().all(|row| row.1 == "unresolved"), "{rows:?}");
    }
    for file in [
        "emit/native/mixed.ts",
        "emit/native/separate.ts",
        "emit/native/different.ts",
        "emit/native/nullable.ts",
        "emit/array.ts",
        "emit/ordinary.ts",
        "emit/automatic/view.tsx",
        "emit/automatic/comment.tsx",
    ] {
        let (code, rows) = check(file);
        assert_eq!(code, Some(0), "{file}");
        assert_eq!(rows[0].1, "resolved");
    }
}

#[test]
fn nested_entries_must_exist_and_export_stars_can_match_empty_text() {
    let (code, rows) = check("src/nested.ts");
    assert_eq!(code, Some(1));
    assert_eq!(
        rows,
        [
            row("plain-kit/kept", "external", Value::Null),
            row("plain-kit/gone", "unresolved", Value::Null),
            row("star-kit/shade", "external", Value::Null),
            row("faded-kit", "unresolved", Value::Null),
            row("glaze-kit", "external", Value::Null),
            row("plain-kit", "external", Value::Null),
        ]
    );
}

#[test]
fn installed_package_subpaths_cover_erased_wildcards_and_missing_exports() {
    let root = fixture("resolve-check-installed-subpaths");
    let run_check = |file: &str, tsconfig: Option<&str>| {
        let mut args = vec![
            "resolve-check",
            file,
            "--root",
            root.to_str().expect("utf8 root"),
            "--format",
            "json",
        ];
        if let Some(cfg) = tsconfig {
            args.extend(["--tsconfig", cfg]);
        }
        let output = run(&args);
        let report: Value = serde_json::from_slice(&output.stdout).expect("resolve-check JSON");
        (output.status.code(), report)
    };

    let (code, valid) = run_check("app/valid.ts", None);
    assert_eq!(code, Some(0), "{valid}");
    assert_eq!(valid["allResolve"], true, "{valid}");
    assert_eq!(valid["unresolved"], json!([]));

    let (code, broken) = run_check("app/broken.ts", None);
    assert_eq!(code, Some(1), "{broken}");
    assert_eq!(
        broken["unresolved"],
        json!([
            "canvas-kit/missing",
            "canvas-kit/elided",
            "canvas-kit/reexported",
            "canvas-kit/internal.js",
            "glyph-pack/icons/missing.css",
            "prism-ui/beta",
            "prism-ui/missing",
            "ledger-sdk/missing",
            "split-kit/missing",
            "ledger-sdk/missing-dyn",
        ])
    );

    let (code, legacy) = run_check("app/broken.ts", Some("tsconfig.legacy.json"));
    assert_eq!(code, Some(0), "{legacy}");
    assert_eq!(legacy["allResolve"], true, "{legacy}");
}

#[test]
fn ambient_declarations_keep_declared_subpaths_external() {
    let root = fixture("resolve-check-ambient-subpaths");
    let run_check = |file: &str, tsconfig: Option<&str>| {
        let mut args = vec![
            "resolve-check",
            file,
            "--root",
            root.to_str().expect("utf8 root"),
            "--format",
            "json",
        ];
        if let Some(cfg) = tsconfig {
            args.extend(["--tsconfig", cfg]);
        }
        let output = run(&args);
        let report: Value = serde_json::from_slice(&output.stdout).expect("resolve-check JSON");
        (output.status.code(), report)
    };

    let (code, valid) = run_check("app/valid.ts", None);
    assert_eq!(code, Some(0), "{valid}");
    assert_eq!(valid["allResolve"], true, "{valid}");

    let (code, report) = run_check("app/index.ts", None);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(
        report["unresolved"],
        json!([
            "canvas-kit/missing",
            "canvas-kit/augmented",
            "canvas-kit/aXbYc",
            "ledger-sdk/missing",
        ])
    );

    let (code, unreadable) = run_check("app/index.ts", Some("tsconfig.unreadable.json"));
    assert_eq!(code, Some(0), "{unreadable}");
    assert_eq!(unreadable["allResolve"], true, "{unreadable}");
}
