use super::common::analyze_project;
use std::path::PathBuf;

fn wrapper_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/queue-wrapper-unit-3904")
}

#[test]
fn enqueue_wrappers_resolve_const_aliases_and_use_effective_call_options() {
    let report = analyze_project(&wrapper_fixture(), None, &[]).unwrap();
    let mut sites: Vec<_> = report
        .producers
        .iter()
        .filter(|site| site.file == "enqueues.ts" && site.job.is_some())
        .map(|site| (site.job.as_deref(), site.line))
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            (Some("aliased"), 8),
            (Some("aliased"), 9),
            (Some("legacy"), 28),
            (Some("unknown-options"), 24),
        ]
    );
    assert!(report
        .edges
        .iter()
        .any(|edge| { edge.from.ends_with("#aliased") && edge.to == "workers.ts" }));
    let invalid_ids: Vec<_> = report
        .check
        .iter()
        .filter(|finding| finding.kind == "invalid-job-id")
        .map(|finding| finding.job.as_deref())
        .collect();
    assert!(invalid_ids.contains(&Some("aliased")));
    assert!(invalid_ids
        .iter()
        .all(|job| job.is_none() || *job == Some("aliased")));
    assert!(report
        .check
        .iter()
        .filter(|finding| finding.job.is_some())
        .all(|finding| {
            !matches!(
                finding.kind.as_str(),
                "mixed-priority" | "missing-job-option"
            )
        }));
}

#[test]
fn enqueue_wrappers_abstain_on_direct_and_aliased_object_mutations() {
    let report = analyze_project(&wrapper_fixture(), None, &[]).unwrap();
    let mut jobs: Vec<_> = report
        .producers
        .iter()
        .filter(|site| site.file == "mutations.ts" && site.job.is_some())
        .map(|site| site.job.as_deref())
        .collect();
    jobs.sort_unstable();
    assert_eq!(
        jobs,
        [
            Some("mutated-dedup-alias"),
            Some("mutated-defaults"),
            Some("mutated-options"),
            Some("mutated-update"),
        ]
    );
    assert!(report
        .check
        .iter()
        .all(|finding| finding.file != "mutations.ts"
            || (finding.job.is_none() && finding.kind != "debounce-ttl")));
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.file == "mutations.ts"
            && diagnostic.line == 46
            && diagnostic.message.contains("debounce-ttl was not judged")
    }));
}

#[test]
fn enqueue_wrapper_controls_keep_exact_sites_and_abstain_on_unknown_evidence() {
    let report = analyze_project(&wrapper_fixture(), None, &[]).unwrap();
    let mut sites: Vec<_> = report
        .producers
        .iter()
        .filter(|site| {
            site.file == "controls.ts" && site.job.is_some() && site.queue_name.is_some()
        })
        .map(|site| (site.line, site.queue_name.as_deref(), site.job.as_deref()))
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            (10, Some("wrapper-unit"), Some("aliased")),
            (11, Some("wrapper-unit"), Some("aliased")),
            (12, Some("wrapper-unit"), Some("aliased")),
            (13, Some("wrapper-unit"), Some("aliased")),
            (14, Some("wrapper-unit"), Some("aliased")),
            (15, Some("wrapper-unit"), Some("aliased")),
            (16, Some("wrapper-unit"), Some("aliased")),
            (17, Some("wrapper-unit"), Some("aliased")),
            (66, Some("wrapper-unit"), Some("aliased")),
            (67, Some("wrapper-unit"), Some("aliased")),
        ],
        "{report:#?}"
    );
    assert!(
        report
            .check
            .iter()
            .all(|finding| finding.file != "controls.ts" || finding.job.is_none()),
        "{report:#?}"
    );
    assert!(
        report
            .producers
            .iter()
            .filter(|site| site.file == "controls.ts"
                && site.job.is_some()
                && site.queue_name.is_some())
            .all(|site| { site.queue_file.as_deref() == Some("controls.ts") }),
        "{report:#?}"
    );
    assert!(
        report
            .edges
            .iter()
            .any(|edge| { edge.from == "controls.ts" && edge.to == "controls.ts#aliased" }),
        "{report:#?}"
    );
    assert!(
        !report
            .edges
            .iter()
            .any(|edge| { edge.from == "controls.ts" && edge.to != "controls.ts#aliased" }),
        "{report:#?}"
    );
}

#[test]
fn returned_wrapper_requires_an_unmodified_processor_token() {
    let report = analyze_project(&wrapper_fixture(), None, &[]).unwrap();
    let lines: Vec<_> = report
        .check
        .iter()
        .filter(|finding| {
            finding.file == "token-origins.ts" && finding.kind == "self-dedup-enqueue"
        })
        .map(|finding| finding.line)
        .collect();
    assert_eq!(lines, [13, 15, 44, 53, 72]);
}

#[test]
fn returned_wrapper_preserves_worker_job_deduplication() {
    let report = analyze_project(&wrapper_fixture(), None, &[]).unwrap();
    assert!(report
        .producers
        .iter()
        .any(|site| { site.file == "feedback.ts" && site.job.as_deref() == Some("aliased") }));
    assert!(report
        .check
        .iter()
        .all(|finding| finding.file != "mutated-token.ts" || finding.kind != "self-dedup-enqueue"));
    let lines: Vec<_> = report
        .check
        .iter()
        .filter(|finding| finding.file == "feedback.ts" && finding.kind == "self-dedup-enqueue")
        .map(|finding| finding.line)
        .collect();
    assert_eq!(lines, [9, 10, 11, 13]);
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.file == "feedback.ts"
            && diagnostic.line == 10
            && diagnostic.message.contains("debounce-ttl was not judged")
    }));
    assert!(report
        .check
        .iter()
        .any(|finding| finding.kind == "invalid-job-id" && finding.file == "enqueues.ts"));
}
