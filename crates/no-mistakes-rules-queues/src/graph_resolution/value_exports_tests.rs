use super::{resolve_value_origin, ValueOrigin, ValueOriginResolution};
use crate::extract_model::FileFacts;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::{
    ImportClassification, ImportResolverFacade, VisiblePathLookup,
};
use no_mistakes_ts_analysis::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[path = "value_exports_tests/defaults.rs"]
mod defaults_tests;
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
