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
