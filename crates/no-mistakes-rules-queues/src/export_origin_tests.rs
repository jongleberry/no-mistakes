use super::{follow_export, ExportEnd, ExportOrigin, FollowKind};
use crate::extract_model::FileFacts;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::{
    ImportClassification, ImportResolverFacade, VisiblePathLookup,
};
use no_mistakes_ts_analysis::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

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
        unreachable!("export origin tests call resolve() directly")
    }

    fn matches_paths_alias(&self, _: &str, _: &Path) -> bool {
        false
    }
}

struct Identity;

impl PathRemapper for Identity {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        Some(path.to_path_buf())
    }
}

fn follow(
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

#[test]
fn missing_facts_are_the_file_where_the_search_ended() {
    let mut shop = FileFacts::default();
    shop.export_from
        .insert("parcels".into(), ("./warehouse".into(), "parcels".into()));
    let facts = HashMap::from([(PathBuf::from("/shop.ts"), shop)]);
    let followed = follow(&facts, "/shop.ts", "parcels", FollowKind::Value);
    assert_eq!(
        followed.end,
        Some(ExportEnd::NoFacts {
            file: PathBuf::from("/warehouse.ts"),
        })
    );
    assert_eq!(followed.seen, ["parcels"]);
}

#[test]
fn bound_default_follows_the_identifier_alias() {
    let file = FileFacts {
        default_export_alias: Some("riderQueue".into()),
        ..FileFacts::default()
    };
    let facts = HashMap::from([(PathBuf::from("/riders.ts"), file)]);
    let followed = follow(
        &facts,
        "/riders.ts",
        crate::facts::class_fields::BOUND_DEFAULT,
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/riders.ts"),
            binding: "riderQueue".into(),
            export: "default".into(),
        }))
    );
}

#[test]
fn a_blocked_stable_export_does_not_continue() {
    let mut file = FileFacts::default();
    file.blocked_enqueue_exports.insert("job".into());
    file.star_exports.push("./warehouse".into());
    let mut warehouse = FileFacts::default();
    warehouse.exported_values.insert("job".into());
    let facts = HashMap::from([
        (PathBuf::from("/shop.ts"), file),
        (PathBuf::from("/warehouse.ts"), warehouse),
    ]);
    let followed = follow(&facts, "/shop.ts", "job", FollowKind::Stable);
    assert_eq!(followed.end, None);
}

#[test]
fn an_explicit_stable_export_does_not_read_a_star() {
    let mut file = FileFacts::default();
    file.explicit_enqueue_exports.insert("job".into());
    file.star_exports.push("./warehouse".into());
    let mut warehouse = FileFacts::default();
    warehouse.exported_values.insert("job".into());
    warehouse
        .stable_exported_strings
        .insert("job".into(), "send".into());
    let facts = HashMap::from([
        (PathBuf::from("/shop.ts"), file),
        (PathBuf::from("/warehouse.ts"), warehouse),
    ]);
    let followed = follow(&facts, "/shop.ts", "job", FollowKind::Stable);
    assert_eq!(followed.end, None);
}

#[test]
fn exported_const_holding_namespace_member_follows_its_reexport() {
    let mut shop = FileFacts::default();
    shop.exported_values.insert("parcels".into());
    shop.string_imports.insert(
        "all.parcels".into(),
        ("./warehouse".into(), "parcels".into()),
    );
    shop.reexports
        .push(("parcels".into(), "all.parcels".into()));
    let mut warehouse = FileFacts::default();
    warehouse.exported_values.insert("parcels".into());
    let facts = HashMap::from([
        (PathBuf::from("/shop.ts"), shop),
        (PathBuf::from("/warehouse.ts"), warehouse),
    ]);
    let followed = follow(&facts, "/shop.ts", "parcels", FollowKind::Value);
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/warehouse.ts"),
            binding: "parcels".into(),
            export: "parcels".into(),
        }))
    );
}

#[test]
fn two_star_exports_to_unread_files_report_both_unread_paths() {
    let mut shop = FileFacts::default();
    shop.star_exports.push("./one".into());
    shop.star_exports.push("./two".into());
    let facts = HashMap::from([(PathBuf::from("/shop.ts"), shop)]);
    let edges = [
        ("/shop.ts", "./one", "/one.ts"),
        ("/shop.ts", "./two", "/two.ts"),
    ];
    let map = edges
        .into_iter()
        .map(|(f, s, t)| ((PathBuf::from(f), s.to_string()), PathBuf::from(t)))
        .collect();
    let followed = follow_export(
        &facts,
        &MapResolver(map),
        &Identity,
        Path::new("/shop.ts"),
        "parcels",
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::NoFacts {
            file: PathBuf::from("/one.ts"),
        })
    );
    assert_eq!(
        followed.unread,
        vec![PathBuf::from("/one.ts"), PathBuf::from("/two.ts")]
    );
}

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

fn map_resolver(edges: &[(&str, &str, &str)]) -> MapResolver {
    MapResolver(
        edges
            .iter()
            .map(|(f, s, t)| ((PathBuf::from(f), (*s).to_string()), PathBuf::from(t)))
            .collect(),
    )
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
fn cached_origin_still_reports_conflict_across_star_branches() {
    let mut shared = FileFacts::default();
    shared.exported_values.insert("parcels".into());
    let mut other = FileFacts::default();
    other.exported_values.insert("parcels".into());
    let left = FileFacts {
        star_exports: vec!["./shared".into()],
        ..FileFacts::default()
    };
    let right = FileFacts {
        star_exports: vec!["./shared".into(), "./other".into()],
        ..FileFacts::default()
    };
    let edges = [
        ("/root.ts", "./left", "/left.ts"),
        ("/root.ts", "./right", "/right.ts"),
        ("/left.ts", "./shared", "/shared.ts"),
        ("/right.ts", "./shared", "/shared.ts"),
        ("/right.ts", "./other", "/other.ts"),
    ];
    for order in [["./left", "./right"], ["./right", "./left"]] {
        let root = FileFacts {
            star_exports: order.into_iter().map(String::from).collect(),
            ..FileFacts::default()
        };
        let facts = HashMap::from([
            (PathBuf::from("/root.ts"), root),
            (PathBuf::from("/left.ts"), left.clone()),
            (PathBuf::from("/right.ts"), right.clone()),
            (PathBuf::from("/shared.ts"), shared.clone()),
            (PathBuf::from("/other.ts"), other.clone()),
        ]);
        let followed = follow_export(
            &facts,
            &map_resolver(&edges),
            &Identity,
            Path::new("/root.ts"),
            "parcels",
            FollowKind::Value,
        );
        assert_eq!(followed.end, None, "order {order:?}: {followed:?}");
    }
}

#[test]
fn cycle_truncated_branch_does_not_hide_origin_on_other_branch() {
    let root = FileFacts {
        star_exports: vec!["./a".into(), "./b".into()],
        ..FileFacts::default()
    };
    let a = FileFacts {
        star_exports: vec!["./x".into(), "./def".into()],
        ..FileFacts::default()
    };
    let x = FileFacts {
        star_exports: vec!["./a".into()],
        ..FileFacts::default()
    };
    let b = FileFacts {
        star_exports: vec!["./x".into()],
        ..FileFacts::default()
    };
    let mut def = FileFacts::default();
    def.exported_values.insert("parcels".into());
    let facts = HashMap::from([
        (PathBuf::from("/root.ts"), root),
        (PathBuf::from("/a.ts"), a),
        (PathBuf::from("/x.ts"), x),
        (PathBuf::from("/b.ts"), b),
        (PathBuf::from("/def.ts"), def),
    ]);
    let edges = [
        ("/root.ts", "./a", "/a.ts"),
        ("/root.ts", "./b", "/b.ts"),
        ("/a.ts", "./x", "/x.ts"),
        ("/a.ts", "./def", "/def.ts"),
        ("/x.ts", "./a", "/a.ts"),
        ("/b.ts", "./x", "/x.ts"),
    ];
    let followed = follow_export(
        &facts,
        &map_resolver(&edges),
        &Identity,
        Path::new("/root.ts"),
        "parcels",
        FollowKind::Value,
    );
    assert_eq!(
        followed.end,
        Some(ExportEnd::Origin(ExportOrigin {
            file: PathBuf::from("/def.ts"),
            binding: "parcels".into(),
            export: "parcels".into(),
        }))
    );
}
