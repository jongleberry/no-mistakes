use super::collect_export_targets;
use super::tests::{exp, make_file};
use crate::codebase::postgres::query_annotation::module_ids::ModuleIds;
use crate::codebase::postgres::query_annotation::{Expr, QueryAnnotationFileFacts};
use crate::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan, TsFileFacts,
};
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn named_export_walk_handles_a_deep_acyclic_barrel_chain() {
    let (_, barrel) = parsed_barrel("barrel.mts");

    let depth = 10_000;
    let paths = (0..=depth).map(|index| PathBuf::from(format!("{index}.mts")));
    let ids = Arc::new(ModuleIds::new(paths.clone()));
    let leaf = QueryAnnotationFileFacts {
        globals: [("revisions".into(), Expr::Number(1))]
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let empty = QueryAnnotationFileFacts::default();
    let mut files: FxHashMap<_, _> = paths
        .take(depth)
        .map(|path| (path, make_file(&empty, barrel.clone(), &ids)))
        .collect();
    let leaf_path = PathBuf::from(format!("{depth}.mts"));
    files.insert(
        leaf_path.clone(),
        make_file(
            &leaf,
            TsFileFacts {
                exported_bindings: vec![exp(None, "revisions")],
                ..Default::default()
            },
            &ids,
        ),
    );
    let mut targets = Vec::new();
    collect_export_targets(
        &files,
        &ids,
        Path::new("0.mts"),
        "revisions",
        &|_, from| {
            let index: usize = from.file_stem()?.to_str()?.parse().ok()?;
            Some(PathBuf::from(format!("{}.mts", index + 1)))
        },
        &mut targets,
    );
    assert_eq!(targets, [ids.id(&leaf_path)]);
}

#[test]
fn named_and_star_reexports_without_a_resolved_target_contribute_no_dependencies() {
    let (path, barrel) = parsed_barrel("unresolved-barrel.mts");
    let ids = Arc::new(ModuleIds::new([path.clone()]));
    let facts = QueryAnnotationFileFacts::default();
    let files = FxHashMap::from_iter([(path.clone(), make_file(&facts, barrel, &ids))]);
    for exported in ["revisions", "from_star"] {
        let mut targets = Vec::new();
        collect_export_targets(&files, &ids, &path, exported, &|_, _| None, &mut targets);
        assert!(targets.is_empty(), "{exported}: {targets:?}");
    }
}

fn parsed_barrel(name: &str) -> (PathBuf, TsFileFacts) {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture/reexport-mutation")
        .join(name);
    let source = std::fs::read_to_string(&fixture).unwrap();
    let barrel = crate::ast::with_program(&fixture, &source, |program, source| {
        collect_file_facts_from_program(
            &fixture,
            TsFactPlan::imports(),
            &TsFactContext::default(),
            source,
            program,
            None,
            None,
        )
    })
    .unwrap();
    (fixture, barrel)
}
