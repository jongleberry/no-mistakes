use super::{resolve_case, resolved, unresolved, with_exported};
use crate::extract_model::{FileFacts, ImportBinding};
use std::collections::HashMap;
use std::path::PathBuf;

#[test]
fn resolves_default_import_aliases_and_export_default_declarations() {
    let default_import = |local: &str| ImportBinding {
        local: local.into(),
        imported: "default".into(),
        source: "./maintenance".into(),
    };
    let mut barrel = FileFacts::default();
    barrel.imports.push(default_import("sweep"));
    barrel.reexports.push(("cleanup".into(), "sweep".into()));
    let mut fwd = FileFacts::default();
    fwd.imports.push(default_import("sweep"));
    fwd.default_export_alias = Some("sweep".into());
    let mut star = FileFacts::default();
    star.star_exports.push("./maintenance".into());
    let local_default = FileFacts {
        default_export_alias: Some("run".into()),
        reexports: vec![("alias".into(), "run".into())],
        ..Default::default()
    };

    let facts = HashMap::from([
        (PathBuf::from("/maintenance.ts"), with_exported("default")),
        (PathBuf::from("/barrel.ts"), barrel),
        (PathBuf::from("/fwd.ts"), fwd),
        (PathBuf::from("/star.ts"), star),
        (PathBuf::from("/local.ts"), local_default),
    ]);
    let edges = [
        ("/barrel.ts", "./maintenance", "/maintenance.ts"),
        ("/fwd.ts", "./maintenance", "/maintenance.ts"),
        ("/star.ts", "./maintenance", "/maintenance.ts"),
    ];
    let expected = resolved("/maintenance.ts", "default");
    assert_eq!(
        resolve_case(&facts, &edges, "/barrel.ts", "cleanup"),
        expected
    );
    assert_eq!(resolve_case(&facts, &edges, "/fwd.ts", "default"), expected);
    assert_eq!(
        resolve_case(&facts, &edges, "/star.ts", "default"),
        unresolved(&["default"])
    );
    let local_canonical = resolved("/local.ts", "alias");
    assert_eq!(
        resolve_case(&facts, &edges, "/local.ts", "alias"),
        local_canonical
    );
    assert_eq!(
        resolve_case(&facts, &edges, "/local.ts", "default"),
        local_canonical
    );
}

#[test]
fn resolves_explicit_export_list_as_default() {
    let mut barrel = FileFacts::default();
    barrel
        .string_imports
        .insert("sweep".into(), ("./maintenance".into(), "sweep".into()));
    barrel.imports.push(ImportBinding {
        local: "sweep".into(),
        imported: "sweep".into(),
        source: "./maintenance".into(),
    });
    barrel.reexports.push(("default".into(), "sweep".into()));
    let mut star = FileFacts::default();
    star.star_exports.push("./maintenance".into());
    let facts = HashMap::from([
        (PathBuf::from("/maintenance.ts"), with_exported("sweep")),
        (PathBuf::from("/barrel.ts"), barrel),
        (PathBuf::from("/star.ts"), star),
    ]);
    let edges = [
        ("/barrel.ts", "./maintenance", "/maintenance.ts"),
        ("/star.ts", "./maintenance", "/maintenance.ts"),
    ];
    assert_eq!(
        resolve_case(&facts, &edges, "/barrel.ts", "default"),
        resolved("/maintenance.ts", "sweep")
    );
    assert_eq!(
        resolve_case(&facts, &edges, "/star.ts", "default"),
        unresolved(&["default"])
    );
}
