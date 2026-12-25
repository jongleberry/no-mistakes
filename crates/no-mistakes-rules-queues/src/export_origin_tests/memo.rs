use super::super::{follow_export, ExportEnd, ExportOrigin, FollowKind};
use super::{Identity, MapResolver};
use crate::extract_model::FileFacts;
use no_mistakes_ts_analysis::ts_resolver::{
    ImportClassification, ImportResolverFacade, VisiblePathLookup,
};
use no_mistakes_ts_analysis::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

struct CountingResolver {
    inner: MapResolver,
    calls: std::sync::atomic::AtomicUsize,
}

impl ImportResolverFacade for CountingResolver {
    fn resolve(&self, specifier: &str, from: &Path) -> Option<PathBuf> {
        self.calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inner.resolve(specifier, from)
    }

    fn resolution_candidates(&self, specifier: &str, from: &Path) -> BTreeSet<PathBuf> {
        self.inner.resolution_candidates(specifier, from)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.inner.visible_files()
    }

    fn classify_import(
        &self,
        specifier: &str,
        from: &Path,
        workspaces: &IndexedWorkspaceMap,
        visible: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        self.inner
            .classify_import(specifier, from, workspaces, visible, kind)
    }

    fn matches_paths_alias(&self, specifier: &str, from: &Path) -> bool {
        self.inner.matches_paths_alias(specifier, from)
    }
}

#[test]
fn diamond_star_branches_visit_each_no_match_subgraph_once() {
    let mut facts = HashMap::new();
    let mut edges = HashMap::new();
    let layers = 18;
    for layer in 1..=layers {
        for side in ["a", "b"] {
            let file = PathBuf::from(format!("/l{layer}{side}.ts"));
            let mut info = FileFacts::default();
            if layer < layers {
                for next in ["a", "b"] {
                    let spec = format!("./l{}{next}", layer + 1);
                    let target = PathBuf::from(format!("/l{}{next}.ts", layer + 1));
                    edges.insert((file.clone(), spec.clone()), target);
                    info.star_exports.push(spec);
                }
            }
            facts.insert(file, info);
        }
    }
    let mut root = FileFacts::default();
    for (spec, target) in [
        ("./l1a", "/l1a.ts"),
        ("./l1b", "/l1b.ts"),
        ("./target", "/target.ts"),
    ] {
        edges.insert(
            (PathBuf::from("/l0.ts"), spec.into()),
            PathBuf::from(target),
        );
        root.star_exports.push(spec.into());
    }
    facts.insert(PathBuf::from("/l0.ts"), root);
    let mut target = FileFacts::default();
    target.exported_values.insert("parcels".into());
    facts.insert(PathBuf::from("/target.ts"), target);

    let resolver = CountingResolver {
        inner: MapResolver(edges),
        calls: std::sync::atomic::AtomicUsize::new(0),
    };
    let followed = follow_export(
        &facts,
        &resolver,
        &Identity,
        Path::new("/l0.ts"),
        "parcels",
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/target.ts"),
            binding: "parcels".into(),
            export: "parcels".into(),
        }))
    );
    assert_eq!(
        resolver.calls.load(std::sync::atomic::Ordering::Relaxed),
        71
    );
}

#[test]
fn cyclic_diamond_star_branches_visit_each_node_once() {
    let mut facts = HashMap::new();
    let mut edges = HashMap::new();
    let layers = 18;
    for layer in 1..=layers {
        for side in ["a", "b"] {
            let file = PathBuf::from(format!("/l{layer}{side}.ts"));
            let mut info = FileFacts::default();
            if layer < layers {
                for next in ["a", "b"] {
                    let spec = format!("./l{}{next}", layer + 1);
                    let target = PathBuf::from(format!("/l{}{next}.ts", layer + 1));
                    edges.insert((file.clone(), spec.clone()), target);
                    info.star_exports.push(spec);
                }
            } else {
                edges.insert((file.clone(), "./l0".into()), PathBuf::from("/l0.ts"));
                info.star_exports.push("./l0".into());
            }
            facts.insert(file, info);
        }
    }
    let mut root = FileFacts::default();
    for (spec, target) in [
        ("./l1a", "/l1a.ts"),
        ("./l1b", "/l1b.ts"),
        ("./target", "/target.ts"),
    ] {
        edges.insert(
            (PathBuf::from("/l0.ts"), spec.into()),
            PathBuf::from(target),
        );
        root.star_exports.push(spec.into());
    }
    facts.insert(PathBuf::from("/l0.ts"), root);
    let mut target = FileFacts::default();
    target.exported_values.insert("parcels".into());
    facts.insert(PathBuf::from("/target.ts"), target);

    let resolver = CountingResolver {
        inner: MapResolver(edges),
        calls: std::sync::atomic::AtomicUsize::new(0),
    };
    let followed = follow_export(
        &facts,
        &resolver,
        &Identity,
        Path::new("/l0.ts"),
        "parcels",
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/target.ts"),
            binding: "parcels".into(),
            export: "parcels".into(),
        }))
    );
    assert_eq!(
        resolver.calls.load(std::sync::atomic::Ordering::Relaxed),
        73
    );
}
