use crate::codebase::ts_resolver::normalize_path;
use crate::fetches::analyze::resolve::{
    relative_string, resolve_import, resolve_import_from_visible,
};
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/nextjs-fetches")
        .join(name)
        .join("fixture")
}

#[test]
fn test_resolve_import_index() {
    let root = fixture("resolve-import-index");
    let current = root.join("main.ts");
    let resolved = resolve_import(&current, "./lib").unwrap();
    assert!(resolved.ends_with("lib/index.ts"));
}

#[test]
fn test_resolve_import_explicit_extension() {
    let root = fixture("resolve-import-explicit-extension");
    let file = root.join("lib.ts");
    let current = root.join("main.ts");
    let resolved = resolve_import(&current, "./lib.ts").unwrap();
    assert_eq!(
        resolved.canonicalize().unwrap(),
        file.canonicalize().unwrap()
    );
}

#[test]
fn test_resolve_import_skips_non_javascript_file() {
    let current = fixture("resolve-import-skips-stylesheet").join("main.ts");
    assert_eq!(resolve_import(&current, "./styles"), None);
}

#[test]
fn test_resolve_import_skips_existing_non_javascript_file_without_extension() {
    let current = fixture("resolve-import-skips-extensionless").join("main.ts");
    assert_eq!(resolve_import(&current, "./legacy"), None);
}

/// Each import is looked up on disk and in a list of visible files.
#[test]
fn test_resolve_import_keeps_a_dotted_name() {
    let root = fixture("resolve-import-dotted-name");
    let files = [
        "Button.client.tsx",
        "Button.tsx",
        "Legacy.jsx",
        "Pair.ts",
        "Pair.tsx",
        "Shape.ts",
        "Shape/index.tsx",
        "chart.js/index.ts",
        "existing.css",
        "theme.css.ts",
        "ui.tsx",
        "ui/index.ts",
    ];
    let visible = files
        .iter()
        .map(|file| normalize_path(&root.join(file)))
        .collect();
    for (importer, specifier, expected) in [
        ("main.ts", "./Button.client", Some("Button.client.tsx")),
        ("main.ts", "./Button", Some("Button.tsx")),
        ("main.ts", "./Button.server", None),
        // An emitted extension stands for its source.
        ("main.ts", "./Button.js", Some("Button.tsx")),
        ("main.ts", "./Button.jsx", Some("Button.tsx")),
        ("main.ts", "./Button.client.js", Some("Button.client.tsx")),
        ("main.ts", "./Legacy.js", Some("Legacy.jsx")),
        ("main.ts", "./Pair", Some("Pair.ts")),
        ("main.ts", "./Pair.jsx", Some("Pair.tsx")),
        // A file comes before a folder of the same name.
        ("main.ts", "./Shape", Some("Shape.ts")),
        ("main.ts", "./Shape/", Some("Shape/index.tsx")),
        ("main.ts", "./chart.js", Some("chart.js/index.ts")),
        ("ui/main.ts", ".", Some("ui/index.ts")),
        ("ui/main.ts", "./", Some("ui/index.ts")),
        ("ui/parts/main.ts", "..", Some("ui/index.ts")),
        ("main.ts", "./theme.css", Some("theme.css.ts")),
        ("main.ts", "./existing.css", None),
        ("main.ts", "./Button.css", None),
    ] {
        let importer = root.join(importer);
        let expected = expected.map(|file| normalize_path(&root.join(file)));
        let on_disk = resolve_import(&importer, specifier);
        assert_eq!(on_disk, expected, "{specifier}");
        let listed = resolve_import_from_visible(&importer, specifier, &visible);
        assert_eq!(listed, expected, "{specifier}");
    }
}

#[test]
fn test_resolve_import_root() {
    assert_eq!(resolve_import(Path::new("page.ts"), "./lib"), None);
}

#[test]
fn test_resolve_import_non_dot_specifier() {
    let dir = tempdir().unwrap();
    let current = dir.path().join("main.ts");

    assert_eq!(resolve_import(&current, "react"), None);
}

#[test]
fn test_resolve_import_none() {
    let dir = tempdir().unwrap();
    let current = dir.path().join("main.ts");
    assert_eq!(resolve_import(&current, "./missing"), None);
}

#[test]
fn test_relative_string_failure() {
    let root = Path::new("/root/a");
    let path = Path::new("/root/b");
    assert_eq!(relative_string(root, path), "/root/b");
}
