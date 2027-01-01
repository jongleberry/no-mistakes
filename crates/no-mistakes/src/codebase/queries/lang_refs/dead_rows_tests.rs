use super::dead_rows::{language_dead_rows, DeadExportRow, DeadExportRows};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/retained-exports/go-cross-embed-chain")
}

fn report(root: &Path, file: &str, names: &[&str]) -> DeadExportRows {
    let names = names
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    language_dead_rows(Path::new(file), &names, Some(root), None)
        .unwrap()
        .expect("Go dead export rows")
}

fn row<'a>(report: &'a DeadExportRows, name: &str) -> &'a DeadExportRow {
    report
        .rows
        .iter()
        .find(|row| row.name == name)
        .unwrap_or_else(|| panic!("missing {name}: {:?}", report.file))
}

fn assert_dead(row: &DeadExportRow) {
    assert!(!row.referenced, "{} referenced", row.name);
    assert!(!row.uncertain, "{} uncertain", row.name);
    assert_eq!(row.reason, None, "{} reason", row.name);
}

#[test]
fn go_embed_edges_cover_generated_dot_shadowed_and_platform_specific_chains() {
    let root = root();
    let base = report(
        &root,
        "base/base.go",
        &["Title", "Label", "DotOnly", "AliasOnly", "Orphan"],
    );
    for name in ["Title", "Label", "DotOnly", "AliasOnly"] {
        let row = row(&base, name);
        assert!(row.uncertain, "{name}");
        assert_eq!(row.reason, Some("go-interface"), "{name}");
    }
    assert_dead(row(&base, "Orphan"));

    for (file, name) in [("cycleb/b.go", "TagDead"), ("opaqueonly/methods.go", "Use")] {
        assert_dead(row(&report(&root, file, &[name]), name));
    }
}

#[test]
fn go_promotions_through_inferred_values_and_underlying_types() {
    let root = root();
    for (file, names) in [
        (
            "base/base.go",
            &["Label", "Caption", "Summary", "Forwarded"][..],
        ),
        ("shapes/types.go", &["Consume"]),
        ("bridge/types.go", &["Local"]),
        ("qualified/types.go", &["Store"]),
        ("pointers/types.go", &["Load"]),
        ("aliases/types.go", &["Read", "Write", "Print"]),
        // Importers can receive values without spelling the unexported type.
        ("shadowbase/base.go", &["Hidden"]),
    ] {
        let result = report(&root, file, names);
        for name in names {
            let method = row(&result, name);
            assert!(method.uncertain, "{name} in {file}");
            assert_eq!(method.reason, Some("go-interface"), "{name}");
        }
    }
    let unused = report(&root, "shapes/types.go", &["Unneeded"]);
    assert_dead(row(&unused, "Unneeded"));
}

#[test]
fn go_interface_consumers_keep_only_required_methods() {
    for case in [
        "go-local-wrapper",
        "go-test-wrapper",
        "go-plain-import",
        "go-plain-test",
        "go-windows-shadow",
        "go-broken-interface",
    ] {
        let fixture = root().with_file_name(case);
        let mut names = vec!["Title", "Orphan"];
        if case == "go-test-wrapper" {
            names.push("TestOnly");
        }
        let result = report(&fixture, "base/base.go", &names);
        assert_dead(row(&result, "Orphan"));
        for name in names.into_iter().filter(|&name| name != "Orphan") {
            let method = row(&result, name);
            assert!(method.uncertain, "{case}: {name}");
            assert_eq!(method.reason, Some("go-interface"), "{case}: {name}");
        }
        assert_eq!(
            result.diagnostics.is_partial(),
            case == "go-broken-interface",
            "{case}"
        );
        if case == "go-broken-interface" {
            let diagnostics = serde_json::to_value(result.diagnostics).unwrap();
            assert_eq!(
                diagnostics["incompleteFiles"][0]["file"],
                "render/render.go"
            );
        }
    }
}

#[test]
fn go_test_only_sort_keeps_sort_interface_methods() {
    let fixture = root().with_file_name("go-test-sort");
    let result = report(&fixture, "base/base.go", &["Len", "Less", "Swap", "Orphan"]);
    for name in ["Len", "Less", "Swap"] {
        assert_eq!(row(&result, name).reason, Some("go-interface"), "{name}");
    }
    assert_dead(row(&result, "Orphan"));
}

#[test]
fn go_test_sort_scoping_ignores_unrelated_and_local_test_types() {
    for case in [
        "go-unrelated-test-sort",
        "go-unrelated-test-unresolved-sort",
    ] {
        let fixture = root().with_file_name(case);
        let result = report(&fixture, "base/base.go", &["Len", "Less", "Swap"]);
        for name in ["Len", "Less", "Swap"] {
            assert_dead(row(&result, name));
        }
    }

    let local_fixture = root().with_file_name("go-same-pkg-test-local-sort");
    let local = report(&local_fixture, "base/base.go", &["Len", "Less", "Swap"]);
    for name in ["Len", "Less", "Swap"] {
        let method = row(&local, name);
        assert!(!method.uncertain, "{name}");
        assert_eq!(method.reason, None, "{name}");
    }
    let view = super::load::prepare_file(Path::new("base/base.go"), Some(&local_fixture), None)
        .unwrap()
        .expect("go view");
    if let super::view::Facts::Lang(facts, project, _) = &view.facts {
        let contracts = crate::codebase::lang_frontends::go_interfaces::contracts(
            project(facts),
            &view.abs_file,
        );
        assert!(contracts.possible.is_empty(), "{:?}", contracts.possible);
        assert!(contracts.retained.is_empty(), "{:?}", contracts.retained);
    } else {
        panic!("expected Go lang facts");
    }

    let related = root().with_file_name("go-related-test-sort");
    let result = report(&related, "base/base.go", &["Len", "Less", "Swap", "Orphan"]);
    for name in ["Len", "Less", "Swap"] {
        let method = row(&result, name);
        assert!(method.uncertain, "{name}");
        assert_eq!(method.reason, Some("go-interface"), "{name}");
    }
    assert_dead(row(&result, "Orphan"));
}

#[test]
fn go_anonymous_interfaces_keep_required_methods_uncertain() {
    let fixture = root().with_file_name("go-anonymous-interface");
    let result = report(
        &fixture,
        "base/base.go",
        &["Param", "Result", "Field", "Local", "Orphan"],
    );
    for name in ["Param", "Result", "Field", "Local"] {
        let method = row(&result, name);
        assert!(method.uncertain, "{name}");
        assert_eq!(method.reason, Some("go-interface"), "{name}");
    }
    assert_dead(row(&result, "Orphan"));
}

#[test]
fn go_test_partial_sort_wrapper_keeps_only_embedded_sort_method() {
    let fixture = root().with_file_name("go-test-partial-sort-wrapper");
    let base = report(&fixture, "base/base.go", &["Less", "Orphan"]);
    let less = row(&base, "Less");
    assert!(less.uncertain);
    assert_eq!(less.reason, Some("go-interface"));
    assert_dead(row(&base, "Orphan"));

    let spare = report(&fixture, "other/spare.go", &["Len", "Less", "Swap"]);
    for name in ["Len", "Less", "Swap"] {
        assert_dead(row(&spare, name));
    }
}

#[test]
fn native_implicit_and_local_uses_keep_zero_importers() {
    let root = root().with_file_name("native-uses");
    let cs = report(&root, "Harbor.cs", &[]);
    let swift = report(&root, "Sources/Harbor/Tide.swift", &[]);
    for (rows, name, reason) in [
        (&cs, "ToString", "csharp-override"),
        (&cs, "Signal", "same-file"),
        (&cs, "Buoy", "same-file"),
        (&swift, "Tide", "same-file"),
        (&swift, "doubled", "same-file"),
        (&swift, "depth", "swift-codable"),
        (&swift, "phase", "swift-codable"),
    ] {
        let result = row(rows, name);
        assert_eq!(result.reason, Some(reason), "{name}");
        assert!(result.uncertain && !result.referenced, "{name}");
        assert_eq!(result.importer_count, 0);
    }
    assert_dead(row(&cs, "Spare"));
    assert_dead(row(&swift, "spare"));
    assert_dead(row(&swift, "preview"));
}
