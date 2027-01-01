use super::{follow_export, FollowKind};
use crate::extract_model::FileFacts;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::{
    ImportClassification, ImportResolverFacade, VisiblePathLookup,
};
use no_mistakes_ts_analysis::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[path = "export_origin_tests/cycles.rs"]
mod cycles;
#[path = "export_origin_tests/direct.rs"]
mod direct;
#[path = "export_origin_tests/memo.rs"]
mod memo;
#[path = "export_origin_tests/stars.rs"]
mod stars;

pub(super) struct MapResolver(pub(super) HashMap<(PathBuf, String), PathBuf>);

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
        unreachable!("export origin tests call resolve() directly")
    }

    fn matches_paths_alias(&self, _: &str, _: &Path) -> bool {
        false
    }
}

pub(super) struct Identity;

impl PathRemapper for Identity {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        Some(path.to_path_buf())
    }
}

pub(super) fn follow(
    facts: &HashMap<PathBuf, FileFacts>,
    from: &str,
    export: &str,
    kind: FollowKind,
) -> super::FollowedExport {
    let edges = [("/shop.ts", "./warehouse", "/warehouse.ts")];
    let map = edges
        .into_iter()
        .map(|(f, s, t)| ((PathBuf::from(f), s.to_string()), PathBuf::from(t)))
        .collect();
    follow_export(
        facts,
        &MapResolver(map),
        &Identity,
        Path::new(from),
        export,
        kind,
    )
}

pub(super) fn map_resolver(edges: &[(&str, &str, &str)]) -> MapResolver {
    MapResolver(
        edges
            .iter()
            .map(|(f, s, t)| ((PathBuf::from(f), (*s).to_string()), PathBuf::from(t)))
            .collect(),
    )
}
