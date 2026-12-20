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
