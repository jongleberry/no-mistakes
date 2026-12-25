use super::{resolve_value_origin, ValueOrigin, ValueOriginResolution};
use crate::extract_model::{FileFacts, ImportBinding};
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::{
    ImportClassification, ImportResolverFacade, VisiblePathLookup,
};
use no_mistakes_ts_analysis::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[path = "value_exports_tests/unresolved.rs"]
mod unresolved_tests;

struct MapResolver(HashMap<(PathBuf, String), PathBuf>);

impl ImportResolverFacade for MapResolver {
    fn resolve(&self, specifier: &str, from: &Path) -> Option<PathBuf> {
        self.0
            .get(&(from.to_path_buf(), specifier.to_string()))
            .cloned()
    }

    fn resolution_candidates(&self, _: &str, _: &Path) -> BTreeSet<PathBuf> {
        BTreeSet::new()
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        None
    }

    fn classify_import(
        &self,
        _: &str,
        _: &Path,
        _: &IndexedWorkspaceMap,
        _: &dyn VisiblePathLookup,
        _: ImportKind,
    ) -> ImportClassification {
        unreachable!("value_exports tests call resolve() directly")
    }

    fn matches_paths_alias(&self, _: &str, _: &Path) -> bool {
        false
    }
}

struct IdentityRemapper;

impl PathRemapper for IdentityRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        Some(path.to_path_buf())
    }
}

pub(super) fn resolve_case(
    facts: &HashMap<PathBuf, FileFacts>,
    edges: &[(&str, &str, &str)],
    path: &str,
    export: &str,
) -> ValueOriginResolution {
    let map = edges
        .iter()
        .map(|(f, s, t)| ((PathBuf::from(f), (*s).to_string()), PathBuf::from(t)))
        .collect();
    resolve_value_origin(
        facts,
        &MapResolver(map),
        &IdentityRemapper,
        Path::new(path),
        export,
    )
}

pub(super) fn resolved(file: &str, export: &str) -> ValueOriginResolution {
    ValueOriginResolution::Resolved(ValueOrigin {
        file: PathBuf::from(file),
        export: export.to_string(),
    })
}

pub(super) fn unresolved(exports: &[&str]) -> ValueOriginResolution {
    ValueOriginResolution::Unresolved {
        seen_exports: exports.iter().map(|s| (*s).to_string()).collect(),
    }
}

pub(super) fn with_exported(name: &str) -> FileFacts {
    let mut f = FileFacts::default();
    f.exported_values.insert(name.to_string());
    f
}

pub(super) fn with_export_from(pairs: &[(&str, &str, &str)]) -> FileFacts {
    let mut f = FileFacts::default();
    for (exp, src, imp) in pairs {
        f.export_from
            .insert((*exp).to_string(), ((*src).to_string(), (*imp).to_string()));
    }
    f
}

#[test]
fn resolves_aliased_export_from_and_local_reexports() {
    let mut index = FileFacts::default();
    index
        .string_imports
        .insert("loc".into(), ("./named".into(), "cleanup".into()));
    index.reexports.push(("tidy".into(), "loc".into()));
    let mut const_alias = with_exported("cleanup");
    const_alias
        .exported_initializers
        .insert("cleanup".into(), "localSweep".into());
    const_alias.string_imports.insert(
        "localSweep".into(),
        ("./maintenance".into(), "sweep".into()),
    );
    let facts = HashMap::from([
        (PathBuf::from("/maintenance.ts"), with_exported("sweep")),
        (
            PathBuf::from("/named.ts"),
            with_export_from(&[("cleanup", "./maintenance", "sweep")]),
        ),
        (PathBuf::from("/index.ts"), index),
        (PathBuf::from("/const.ts"), const_alias),
    ]);
    let edges = [
        ("/named.ts", "./maintenance", "/maintenance.ts"),
        ("/index.ts", "./named", "/named.ts"),
        ("/const.ts", "./maintenance", "/maintenance.ts"),
    ];
    let expected = resolved("/maintenance.ts", "sweep");
    assert_eq!(
        resolve_case(&facts, &edges, "/named.ts", "cleanup"),
        expected
    );
    assert_eq!(resolve_case(&facts, &edges, "/index.ts", "tidy"), expected);
    assert_eq!(
        resolve_case(&facts, &edges, "/const.ts", "cleanup"),
        expected
    );
}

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
