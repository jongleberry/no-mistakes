use super::common::analyze_project;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-single-flight")
        .join(name)
}

fn single_flight_targets(name: &str) -> Vec<String> {
    let report = analyze_project(&fixture(name), None, &[]).unwrap();
    report
        .check
        .iter()
        .filter(|finding| finding.kind == "single-flight-ordering")
        .map(|finding| {
            finding
                .message
                .split(" can run concurrently")
                .next()
                .unwrap()
                .to_string()
        })
        .collect()
}

#[test]
fn saved_single_flight_fixtures_report_their_configured_targets() {
    let cases: &[(&str, &[&str])] = &[
        ("bullmq-counter", &[]),
        ("cross-library-bullmq-counter", &[]),
        ("cross-library-factory", &["maintenance.ts#sweep"]),
        ("cross-library-glide", &["maintenance.ts#sweep"]),
        ("default", &[]),
        ("different", &["@fixture/maintenance#sweep"]),
        ("dynamic-alias", &["@fixture/maintenance#sweep"]),
        ("dynamic-ambiguous", &[]),
        ("dynamic-disjoint", &["@fixture/maintenance#sweep"]),
        ("fallthrough", &["@fixture/maintenance#sweep"]),
        (
            "key-binding",
            &["@fixture/maintenance#sweep", "@fixture/maintenance#prune"],
        ),
        ("key-param-shadow", &[]),
        ("key-reassigned", &[]),
        ("key-template-shadow", &[]),
        ("local-break", &["@fixture/maintenance#sweep"]),
        (
            "loop-do-continue",
            &[
                "@fixture/maintenance#sweepLabeled",
                "@fixture/maintenance#sweepUnlabeled",
            ],
        ),
        (
            "loop-local-break",
            &[
                "@fixture/maintenance#sweepFor",
                "@fixture/maintenance#sweepForIn",
                "@fixture/maintenance#sweepForOf",
                "@fixture/maintenance#sweepWhile",
            ],
        ),
        ("loop-outer-break", &[]),
        ("module-distinct", &[]),
        ("module-reexport", &["shared/maintenance.ts#sweep"]),
        ("module-reexport-alias", &["shared/maintenance.ts#sweep"]),
        ("module-reexport-alias-counter", &[]),
        ("module-reexport-counter", &[]),
        (
            "module-reexport-default",
            &["shared/maintenance.ts#default"],
        ),
        (
            "module-reexport-default-list",
            &["shared/maintenance.ts#sweep"],
        ),
        ("module-reexport-default-counter", &[]),
        ("module-reexport-unresolved", &[]),
        ("module-reexport-unresolved-counter", &[]),
        ("module-reexport-variable", &["shared/maintenance.ts#sweep"]),
        ("module-reexport-variable-counter", &[]),
        ("module-same", &["shared/maintenance.ts#sweep"]),
        ("nested-break", &["@fixture/maintenance#sweep"]),
        ("outer-break", &[]),
        ("queues", &["@fixture/maintenance#sweep"]),
        ("shared", &[]),
    ];
    for (name, expected) in cases {
        assert_eq!(
            single_flight_targets(name),
            *expected,
            "fixture {name} should report the expected single-flight targets"
        );
    }
}

fn producer_libraries(
    name: &str,
) -> Vec<Option<no_mistakes_queue_engine::extract_model::QueueLibrary>> {
    let prepared = super::common::prepare_test_project(&fixture(name), None, &[]).unwrap();
    let resolver = prepared.resolver();
    let remapper = super::common::FactsPathRemapper::from_facts(&prepared.facts);
    no_mistakes_queue_engine::resolve_queue_relationships_with_resolver(
        &prepared.root,
        &prepared.facts,
        &resolver,
        &remapper,
        &no_mistakes_queue_engine::EmptyTestScope,
        |_, producers, _, _| {
            producers
                .into_iter()
                .map(|producer| producer.library)
                .collect()
        },
    )
}

#[test]
fn queue_library_provenance_covers_aliases_imports_and_factories() {
    use no_mistakes_queue_engine::extract_model::QueueLibrary;
    for (fixture, expected) in [
        ("bullmq-counter", Some(QueueLibrary::BullMq)),
        ("cross-library-bullmq-counter", Some(QueueLibrary::BullMq)),
        ("cross-library-glide", Some(QueueLibrary::GlideMq)),
        ("cross-library-factory", None),
    ] {
        let libraries = producer_libraries(fixture);
        assert_eq!(libraries.len(), 2, "{fixture}: {libraries:?}");
        assert!(
            libraries.iter().all(|library| *library == expected),
            "{fixture}: {libraries:?}"
        );
    }
}

#[test]
fn unresolved_reexport_origin_reports_only_configured_abstention() {
    use no_mistakes_queue_engine::types::DiagnosticKind;

    let unresolved = analyze_project(&fixture("module-reexport-unresolved"), None, &[]).unwrap();
    let abstentions: Vec<_> = unresolved
        .diagnostics
        .iter()
        .filter(|diag| diag.kind == DiagnosticKind::PolicyAbstention)
        .collect();
    assert_eq!(abstentions.len(), 1, "{abstentions:?}");
    assert_eq!(abstentions[0].file, "b/family.ts");
    assert_eq!(abstentions[0].line, 9);
    assert!(
        abstentions[0].message.contains("shared/index.ts#sweep"),
        "{abstentions:?}"
    );

    let counter =
        analyze_project(&fixture("module-reexport-unresolved-counter"), None, &[]).unwrap();
    let counter_abstentions: Vec<_> = counter
        .diagnostics
        .iter()
        .filter(|diag| diag.kind == DiagnosticKind::PolicyAbstention)
        .collect();
    assert!(counter_abstentions.is_empty(), "{counter_abstentions:?}");
}
