use super::project;
use crate::postgres::query_annotation;
use crate::postgres::{
    embedded::scoped_bindings::from_configured_module, extract_embedded_sql_from_program,
    EmbeddedSqlOptions,
};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::ts_source::{
    facts::{collect_file_facts_from_program, TsFactContext, TsFactPlan},
    FileIdMap,
};
use no_mistakes_core::fx::{fx_map, FxHashMap};
use no_mistakes_postgres_engine::query_annotation::evaluate::File;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn prepared() -> FileIdMap<CheckFileFacts> {
    prepared_fixture(
        "helper-tracing-target-reuse",
        &[
            "entry",
            "barrel",
            "origin",
            "left",
            "right",
            "other",
            "cycle-a",
            "cycle-b",
            "nested-a/entry",
            "nested-a/origin",
            "nested-b/entry",
            "nested-b/origin",
        ],
    )
}

pub(super) fn prepared_fixture(name: &str, names: &[&str]) -> FileIdMap<CheckFileFacts> {
    prepared_fixture_with_profiles(
        name,
        names,
        &[
            EmbeddedSqlOptions::configured("@app/db", &[]),
            EmbeddedSqlOptions::configured("@app/other", &[]),
        ],
    )
}

pub(super) fn prepared_fixture_with_profiles(
    name: &str,
    names: &[&str],
    profiles: &[EmbeddedSqlOptions],
) -> FileIdMap<CheckFileFacts> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-require-query-annotation/fixture")
        .join(name)
        .canonicalize()
        .unwrap();
    names
        .iter()
        .map(|name| {
            let path = root.join(format!("{name}.mts"));
            let source = std::fs::read_to_string(&path).unwrap();
            let file = no_mistakes_core::ast::with_program(&path, &source, |program, _| {
                let mut __s = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
                __s.ts = Arc::new(collect_file_facts_from_program(
                    &path,
                    TsFactPlan {
                        imports: true,
                        module_bindings: true,
                        ..Default::default()
                    },
                    &TsFactContext::default(),
                    &source,
                    program,
                    None,
                    None,
                ));
                __s.postgres_file = crate::postgres::check_analysis::file::PostgresFileFacts {
                    query_annotation: profiles
                        .iter()
                        .map(|options| {
                            (
                                options.clone(),
                                query_annotation::collect(program, &source, options),
                            )
                        })
                        .collect(),
                    embedded_sql: profiles
                        .iter()
                        .map(|options| {
                            (
                                Arc::new(options.clone()),
                                extract_embedded_sql_from_program(&path, program, &source, options)
                                    .into(),
                            )
                        })
                        .collect(),
                    ..Default::default()
                }
                .into_payload();
                __s.source = Some(source.clone().into());
                __s
            })
            .unwrap();
            (path, file)
        })
        .collect()
}

// Frozen pre-pruning selector: parity tests must keep its uncertainty seeds.
struct LegacyVisit {
    index: usize,
    low: usize,
    active: bool,
    demanded: bool,
}

include!("legacy_demand_test_helpers.rs");

#[test]
fn profile_batch_merges_in_the_same_order_with_one_or_four_workers() {
    let run = |threads| {
        let mut files = prepared();
        let candidates = files.keys().cloned().collect::<BTreeSet<_>>();
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| {
                project(&mut files, |specifier, from| {
                    let target = from.parent().unwrap().join(specifier).with_extension("mts");
                    candidates.contains(&target).then_some(target)
                });
            });
        files
            .iter()
            .flat_map(|(path, file)| {
                file.postgres()
                    .query_annotation
                    .iter()
                    .map(move |(profile, facts)| {
                        ((path.clone(), profile.clone()), facts.calls.clone())
                    })
            })
            .collect::<BTreeMap<_, _>>()
    };
    // Contextual preference depends on root order; worker scheduling must not.
    assert_eq!(run(1), run(4));
}

#[test]
fn mixed_profile_scopes_match_separate_profile_projections() {
    let run = |only: Option<&str>| {
        let mut files = prepared();
        for (path, file) in &mut files {
            // Model distinct include scopes while retaining shared/cyclic helpers.
            file.postgres_mut().query_annotation.retain(|(profile, _)| {
                let selected = if path.components().any(|part| part.as_os_str() == "nested-a") {
                    profile.import_specifier == "@app/db"
                } else if path.components().any(|part| part.as_os_str() == "nested-b") {
                    profile.import_specifier == "@app/other"
                } else {
                    true
                };
                selected && only.is_none_or(|name| profile.import_specifier == name)
            });
        }
        let candidates = files.keys().cloned().collect::<BTreeSet<_>>();
        project(&mut files, |specifier, from| {
            let target = from.parent().unwrap().join(specifier).with_extension("mts");
            candidates.contains(&target).then_some(target)
        });
        files
            .iter()
            .flat_map(|(path, file)| {
                file.postgres()
                    .query_annotation
                    .iter()
                    .map(move |(profile, facts)| {
                        ((path.clone(), profile.clone()), facts.calls.clone())
                    })
            })
            .collect::<BTreeMap<_, _>>()
    };
    let mut separate = run(Some("@app/db"));
    separate.extend(run(Some("@app/other")));
    assert_eq!(run(None), separate);
}
