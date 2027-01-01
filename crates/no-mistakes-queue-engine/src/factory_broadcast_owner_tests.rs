use super::{factory_shape, Shape};
use crate::extract_model::WorkerFactory;
use crate::extract_model::{FileFacts, WorkerSite};
use crate::facts::ImportBinding;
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
        unreachable!("owner tests call resolve() directly")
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

fn worker() -> WorkerSite {
    WorkerSite {
        file: PathBuf::from("/implementation.ts"),
        library: None,
        line: 3,
        queue_name: None,
        queue_name_import: None,
        broadcast: true,
        broadcast_uncertain: false,
        worker_factory: None,
        broadcast_options_parameter: Some(2),
        subjects: Vec::new(),
        subject_imports: Vec::new(),
        subjects_unreadable: false,
        jobs: Vec::new(),
        job_imports: Vec::new(),
        dynamic_dispatch: false,
        processor_specifier: None,
        processor_file: None,
        sweep_calls: Vec::new(),
        wildcard: true,
        local_processor: false,
        dispatch_read: false,
        dispatch_uncertain: false,
        class_worker: false,
    }
}

fn implementation(broadcast: bool) -> FileFacts {
    let mut file = FileFacts::default();
    file.exported_values.insert("createWorker".into());
    file.forwarding
        .constructors
        .insert(0, "createWorker".into());
    file.workers.push(WorkerSite {
        broadcast,
        ..worker()
    });
    file
}

fn consumer(imported: &str) -> FileFacts {
    let mut file = FileFacts::default();
    file.imports.push(ImportBinding {
        local: "createWorker".into(),
        imported: imported.into(),
        source: "./barrel".into(),
    });
    file
}

fn shape_for(facts: &HashMap<PathBuf, FileFacts>, edges: &[(&str, &str, &str)]) -> Option<Shape> {
    let resolver = MapResolver(
        edges
            .iter()
            .map(|(from, source, target)| {
                (
                    (PathBuf::from(from), (*source).into()),
                    PathBuf::from(target),
                )
            })
            .collect(),
    );
    factory_shape(
        facts,
        facts.get(Path::new("/consumer.ts")).unwrap(),
        Path::new("/consumer.ts"),
        &WorkerFactory {
            namespace: None,
            callee: "createWorker".into(),
        },
        &resolver,
        &Identity,
    )
}

#[test]
fn a_renamed_reexport_follows_the_implementation() {
    let mut barrel = FileFacts::default();
    barrel.export_from.insert(
        "makeWorker".into(),
        ("./implementation".into(), "createWorker".into()),
    );
    let facts = HashMap::from([
        (PathBuf::from("/consumer.ts"), consumer("makeWorker")),
        (PathBuf::from("/barrel.ts"), barrel),
        (PathBuf::from("/implementation.ts"), implementation(true)),
    ]);
    let shape = shape_for(
        &facts,
        &[
            ("/consumer.ts", "./barrel", "/barrel.ts"),
            ("/barrel.ts", "./implementation", "/implementation.ts"),
        ],
    );
    assert!(matches!(shape, Some(Shape::Forwarded(2))));
}

#[test]
fn ambiguous_plain_worker_factories_stay_ordinary() {
    let mut barrel = FileFacts::default();
    barrel.star_exports = vec!["./one".into(), "./two".into()];
    let facts = HashMap::from([
        (PathBuf::from("/consumer.ts"), consumer("createWorker")),
        (PathBuf::from("/barrel.ts"), barrel),
        (PathBuf::from("/one.ts"), implementation(false)),
        (PathBuf::from("/two.ts"), implementation(false)),
    ]);
    let shape = shape_for(
        &facts,
        &[
            ("/consumer.ts", "./barrel", "/barrel.ts"),
            ("/barrel.ts", "./one", "/one.ts"),
            ("/barrel.ts", "./two", "/two.ts"),
        ],
    );
    assert!(shape.is_none());
}

#[test]
fn a_missing_implementation_is_uncertain() {
    let mut barrel = FileFacts::default();
    barrel.export_from.insert(
        "createWorker".into(),
        ("./implementation".into(), "createWorker".into()),
    );
    let facts = HashMap::from([
        (PathBuf::from("/consumer.ts"), consumer("createWorker")),
        (PathBuf::from("/barrel.ts"), barrel),
    ]);
    let shape = shape_for(
        &facts,
        &[
            ("/consumer.ts", "./barrel", "/barrel.ts"),
            ("/barrel.ts", "./implementation", "/implementation.ts"),
        ],
    );
    assert!(matches!(shape, Some(Shape::Uncertain)));
}

#[test]
fn an_unread_star_branch_makes_the_shape_uncertain() {
    let mut barrel = FileFacts::default();
    barrel.star_exports = vec!["./one".into(), "./missing".into()];
    let facts = HashMap::from([
        (PathBuf::from("/consumer.ts"), consumer("createWorker")),
        (PathBuf::from("/barrel.ts"), barrel),
        (PathBuf::from("/one.ts"), implementation(true)),
    ]);
    let shape = shape_for(
        &facts,
        &[
            ("/consumer.ts", "./barrel", "/barrel.ts"),
            ("/barrel.ts", "./one", "/one.ts"),
        ],
    );
    assert!(matches!(shape, Some(Shape::Uncertain)));
}
