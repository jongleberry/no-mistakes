use super::tests::dead_value;
use serde_json::Value;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/retained-exports/go-cross-embed-chain")
}

fn row<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing {name}: {report}"))
}

#[test]
fn go_embed_edges_cover_generated_dot_shadowed_and_platform_specific_chains() {
    let root = root();
    let base = dead_value(
        &root,
        "base/base.go",
        &["Title", "Label", "DotOnly", "AliasOnly", "Orphan"],
    );
    for name in ["Title", "Label", "DotOnly"] {
        assert_eq!(row(&base, name)["uncertain"], true, "{name}: {base}");
        assert_eq!(row(&base, name)["reason"], "go-interface", "{name}: {base}");
    }
    for name in ["AliasOnly", "Orphan"] {
        assert!(row(&base, name).get("uncertain").is_none(), "{base}");
    }
    assert_eq!(base["anyDead"], true, "{base}");

    for (file, name) in [
        ("shadowbase/base.go", "Hidden"),
        ("cycleb/b.go", "TagDead"),
        ("opaqueonly/methods.go", "Use"),
    ] {
        let report = dead_value(&root, file, &[name]);
        assert_eq!(report["anyDead"], true, "{file} {name}: {report}");
        assert!(row(&report, name).get("uncertain").is_none(), "{report}");
    }
}
