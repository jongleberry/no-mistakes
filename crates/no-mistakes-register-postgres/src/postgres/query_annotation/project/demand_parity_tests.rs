use super::super::project;
use super::tests::{legacy_demand_roots, prepared_fixture};
use super::{merge, prepare};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_postgres_engine::query_annotation::evaluate::ExecutionEvents;
use no_mistakes_postgres_engine::query_annotation::project::evaluator;
use no_mistakes_postgres_engine::query_annotation::project::merge as projection;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const NAMES: &[&str] = &[
    "executor",
    "caller",
    "barrel",
    "entry",
    "cycle-a",
    "cycle-b",
    "unrelated",
    "unrelated-chain",
    "unrelated-cycle-a",
    "unrelated-cycle-b",
    "unresolved",
    "opaque-consumer",
    "computed",
    "dynamic",
    "required",
    "type-only",
    "unknown-callback",
    "literal-await",
];

#[test]
fn actual_executor_seeds_preserve_every_legacy_event_and_both_public_projections() {
    let files = prepared_fixture("helper-tracing-demand-roots", NAMES);
    let candidates = files.keys().cloned().collect::<BTreeSet<_>>();
    let resolve = |specifier: &str, from: &Path| {
        let target = from.parent().unwrap().join(specifier).with_extension("mts");
        candidates.contains(&target).then_some(target)
    };
    let profile_host = prepare::Profiles(&files);
    let profiles = prepare::profiles(&profile_host, &resolve);
    for profile in profiles {
        let old_roots = legacy_demand_roots(&profile.files, &profile.options, &resolve);
        let selected = profile
            .roots
            .iter()
            .map(PathBuf::as_path)
            .collect::<BTreeSet<_>>();
        assert!(selected.iter().all(|path| old_roots.contains(path)));
        if profile.options.import_specifier == "@app/db" {
            for name in ["unknown-callback", "literal-await", "cycle-a", "cycle-b"] {
                assert!(selected
                    .iter()
                    .any(|path| path.file_stem().unwrap() == name));
            }
            assert!(old_roots.len() > selected.len());
        }
        let run = |roots: Vec<&Path>| {
            let mut roots = roots;
            roots.sort();
            let mut events = ExecutionEvents::new();
            for path in roots {
                let mut evaluator =
                    evaluator::new(&profile.files, &resolve, profile.untrusted_array_intrinsics);
                evaluator.run(path);
                // A removed root must be incapable of any event, even generic
                // events; filtering favorable findings would be unsound.
                if !selected.contains(path) {
                    assert!(evaluator.events.is_empty(), "{}", path.display());
                }
                for (call, values) in evaluator.events {
                    events.entry(call).or_default().extend(values);
                }
            }
            events
        };
        let old_events = run(old_roots);
        let new_events = run(selected.iter().copied().collect());
        assert!(
            old_events == new_events,
            "all event values and order must match"
        );
        let originals = files
            .keys()
            .map(|path| (path.clone(), path.clone()))
            .collect();
        // Annotation and executed-SQL reductions have different contextual
        // preferences. Compare the complete outputs of both, not only findings.
        for collect_executed in [false, true] {
            let apply = |events| {
                let mut output = project::ProjectedCalls::new();
                let mut copies = prepared_fixture("helper-tracing-demand-roots", NAMES);
                merge::apply(
                    &mut copies,
                    &originals,
                    &profile.options,
                    projection::reduce(events, collect_executed),
                    &mut output,
                );
                let calls = copies
                    .iter()
                    .map(|(path, file)| {
                        (
                            path.clone(),
                            file.postgres()
                                .query_annotation
                                .iter()
                                .map(|(options, facts)| (options.clone(), facts.calls.clone()))
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect::<BTreeMap<_, _>>();
                (calls, output)
            };
            assert_eq!(apply(old_events.clone()), apply(new_events.clone()));
        }
    }
}
