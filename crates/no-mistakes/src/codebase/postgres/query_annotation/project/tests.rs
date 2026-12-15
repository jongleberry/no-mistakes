use super::{project, File};
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::postgres::query_annotation;
use crate::codebase::postgres::{
    embedded::scoped_bindings::from_configured_module, extract_embedded_sql_from_program,
    EmbeddedSqlOptions,
};
use crate::codebase::ts_source::{
    facts::{collect_file_facts_from_program, TsFactContext, TsFactPlan},
    FileIdMap,
};
use crate::fx::{fx_map, FxHashMap};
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
            let file = crate::ast::with_program(&path, &source, |program, _| CheckFileFacts {
                ts: Arc::new(collect_file_facts_from_program(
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
                )),
                postgres_file: crate::codebase::postgres::check_analysis::file::PostgresFileFacts {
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
                                options.clone(),
                                extract_embedded_sql_from_program(&path, program, &source, options),
                            )
                        })
                        .collect(),
                    ..Default::default()
                }
                .into_payload(),
                source: Some(source.clone().into()),
                ..Default::default()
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

struct LegacyFrame<'a> {
    path: &'a Path,
    next_import: usize,
}

/// Project reachability directly from the prepared module catalog. Annotation
/// projection runs before DepGraph construction and also serves supplied-file
/// extraction; rebuilding a codebase graph here would change resolver semantics.
/// Iterative Tarjan traversal needs no competing forward/reverse adjacency and
/// keeps long import chains off the native stack. Completed SCCs are bottom-up.
pub(super) fn legacy_demand_roots<'a>(
    files: &'a FxHashMap<PathBuf, File<'_>>,
    options: &EmbeddedSqlOptions,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Vec<&'a Path> {
    let mut visits: FxHashMap<&Path, LegacyVisit> = fx_map();
    let mut component = Vec::new();
    let mut frames = Vec::<LegacyFrame<'_>>::new();
    for path in files.keys() {
        if visits.contains_key(path.as_path()) {
            continue;
        }
        enter_legacy(path, files, &mut visits, &mut component, &mut frames);
        while let Some(frame) = frames.last_mut() {
            let path = frame.path;
            let module = &files[path].module;
            // A positive answer cannot change: classify the remaining targets
            // independently later instead of resolving unused imports here.
            let import = if visits[path].demanded {
                None
            } else {
                module.ts.imports.get(frame.next_import)
            };
            if let Some(import) = import {
                frame.next_import += 1;
                if import.kind == ImportKind::Type {
                    continue;
                }
                // Configured SQL sources remain demand seeds even when their
                // implementation resolves outside this profile's fact catalog.
                // `from_configured_module` is true for an empty specifier, which
                // is how executor names match any module. That must not seed
                // every non-type import when `importSpecifier` is omitted.
                if (!options.import_specifier.is_empty()
                    && from_configured_module(&import.specifier, &options.import_specifier))
                    || options.trusted_sql_tags.iter().any(|tag| {
                        !tag.module.is_empty()
                            && !tag.name.is_empty()
                            && from_configured_module(&import.specifier, &tag.module)
                    })
                {
                    visits.get_mut(path).unwrap().demanded = true;
                    continue;
                }
                // Dynamic/computed imports are never grounds for pruning,
                // even when their currently visible literal target resolves.
                if import.computed || import.kind == ImportKind::Dynamic {
                    visits.get_mut(path).unwrap().demanded = true;
                }
                if import.computed {
                    continue;
                }
                let Some(target) = module.target(&import.specifier, path, resolve) else {
                    visits.get_mut(path).unwrap().demanded = true;
                    continue;
                };
                // A successfully resolved edge outside the prepared catalog
                // cannot lead back to a catalog executor. Parse-failed inventory
                // files are omitted from that catalog and are the same dead end
                // only while a parse failure yields no query facts. If recovery
                // later emits partial facts, this edge must stay conservative.
                // Keep unresolved edges conservative without conflating these
                // two outcomes.
                let Some((target, _)) = files.get_key_value(target) else {
                    continue;
                };
                let target = target.as_path();
                if let Some(child) = visits.get(target) {
                    let low = child.active.then_some(child.index);
                    let demanded = child.demanded;
                    let parent = visits.get_mut(path).unwrap();
                    if let Some(low) = low {
                        parent.low = parent.low.min(low);
                    }
                    parent.demanded |= demanded;
                } else {
                    enter_legacy(target, files, &mut visits, &mut component, &mut frames);
                }
                continue;
            }
            let low = visits[path].low;
            if visits[path].index == low {
                let start = component
                    .iter()
                    .rposition(|member| *member == path)
                    .unwrap();
                let demanded = component[start..]
                    .iter()
                    .any(|member| visits[member].demanded);
                for member in component.drain(start..) {
                    let visit = visits.get_mut(member).unwrap();
                    visit.active = false;
                    visit.demanded = demanded;
                }
            }
            frames.pop();
            if let Some(parent) = frames.last() {
                let demanded = visits[path].demanded;
                let parent = visits.get_mut(parent.path).unwrap();
                parent.low = parent.low.min(low);
                parent.demanded |= demanded;
            }
        }
    }
    visits
        .into_iter()
        .filter_map(|(path, visit)| visit.demanded.then_some(path))
        .collect()
}

fn enter_legacy<'a>(
    path: &'a Path,
    files: &FxHashMap<PathBuf, File<'_>>,
    visits: &mut FxHashMap<&'a Path, LegacyVisit>,
    component: &mut Vec<&'a Path>,
    frames: &mut Vec<LegacyFrame<'a>>,
) {
    let index = visits.len();
    visits.insert(
        path,
        LegacyVisit {
            index,
            low: index,
            active: true,
            demanded: !files[path].executors.is_empty(),
        },
    );
    component.push(path);
    frames.push(LegacyFrame {
        path,
        next_import: 0,
    });
}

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
