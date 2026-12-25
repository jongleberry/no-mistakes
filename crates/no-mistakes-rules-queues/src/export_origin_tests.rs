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
