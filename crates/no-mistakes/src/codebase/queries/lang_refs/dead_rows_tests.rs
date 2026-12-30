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
    for name in ["Title", "Label", "DotOnly"] {
        let row = row(&base, name);
        assert!(row.uncertain, "{name}");
        assert_eq!(row.reason, Some("go-interface"), "{name}");
    }
    for name in ["AliasOnly", "Orphan"] {
        assert_dead(row(&base, name));
    }

    for (file, name) in [
        ("shadowbase/base.go", "Hidden"),
        ("cycleb/b.go", "TagDead"),
        ("opaqueonly/methods.go", "Use"),
    ] {
        assert_dead(row(&report(&root, file, &[name]), name));
    }
}
