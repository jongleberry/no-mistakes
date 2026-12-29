use super::common::{analyze_project, fixture};
use no_mistakes_queue_engine::types::{DiagnosticKind, EdgeKind};
use std::collections::BTreeSet;

#[test]
fn every_readable_arm_supplies_its_own_targets() {
    let report = analyze_project(&fixture("processor-pairs"), None, &[]).unwrap();
    let mut edges = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut unmatched = Vec::new();
    // Each case has its own queue file because public job nodes use file#job.
    for form in ["direct", "const"] {
        for op in ["ternary", "or", "coalesce"] {
            for left in ['u', 'f', 'l', 'i', 'x'] {
                for right in ['u', 'f', 'l', 'i', 'x'] {
                    let name = format!("{form}-{op}-{left}{right}");
                    let file = format!("{name}.ts");
                    // A function literal is always truthy and non-nullish.
                    let right = if left == 'i' && op != "ternary" {
                        left
                    } else {
                        right
                    };
                    let arms = [left, right];
                    if arms.contains(&'x') {
                        warnings.push((file.clone(), DiagnosticKind::ProcessorWarning));
                        if !arms.contains(&'u') && !arms.contains(&'l') {
                            warnings.push((file.clone(), DiagnosticKind::CheckAbstention));
                        }
                    }
                    for job in ["send-email", "send-digest", "send-invoice"] {
                        let mut matched = false;
                        for (arm, side) in [(left, "a"), (right, "b")] {
                            let target = match arm {
                                'u' => format!("all-{side}.ts"),
                                'f' if job == "send-email" => "email.ts".to_owned(),
                                'l' => file.clone(),
                                'i' if job == "send-digest" => file.clone(),
                                _ => continue,
                            };
                            edges.insert((format!("{file}#{job}"), target));
                            matched = true;
                        }
                        if !matched && !arms.contains(&'x') {
                            unmatched.push((name.clone(), job.to_owned()));
                        }
                    }
                }
            }
        }
    }
    assert_eq!(report.workers.len(), 150);
    let actual: BTreeSet<_> = report
        .edges
        .into_iter()
        .filter(|e| e.kind == EdgeKind::QueueWorker)
        .map(|e| (e.from, e.to))
        .collect();
    assert_eq!(actual.symmetric_difference(&edges).next(), None);
    let mut warned: Vec<_> = report
        .diagnostics
        .into_iter()
        .map(|d| (d.file, d.kind))
        .collect();
    warned.sort();
    warnings.sort();
    assert_eq!(warned, warnings);
    let mut findings: Vec<_> = report
        .check
        .into_iter()
        .map(|f| {
            assert_eq!(f.kind, "unmatched-producer");
            (f.queue_name.unwrap(), f.job.unwrap())
        })
        .collect();
    findings.sort();
    unmatched.sort();
    assert_eq!(findings, unmatched);
}

#[test]
fn shared_filter_checks_each_registration_against_its_own_queue() {
    let report = analyze_project(&fixture("shared-filtered"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty());
    let mut findings: Vec<_> = report
        .check
        .iter()
        .map(|f| {
            assert_eq!(f.kind, "unmatched-worker");
            (f.queue_name.as_deref().unwrap(), f.job.as_deref().unwrap())
        })
        .collect();
    findings.sort_unstable();
    assert_eq!(findings, [("a", "two"), ("b", "one")]);
    let mut edges: Vec<_> = report
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::QueueWorker)
        .map(|e| (e.from.as_str(), e.to.as_str()))
        .collect();
    edges.sort_unstable();
    assert_eq!(
        edges,
        [
            ("worker.ts#one", "worker.ts"),
            ("worker.ts#two", "worker.ts")
        ]
    );
}

#[test]
fn selected_export_controls_edges_and_unmatched_producers() {
    let report = analyze_project(&fixture("selected-export"), None, &[]).unwrap();
    for name in [
        "named",
        "defaulted",
        "filtered",
        "barrel",
        "choice",
        "dead",
        "importedFallback",
        "opaque",
    ] {
        for job in ["a", "b"] {
            let from = format!("{name}.ts#{job}");
            let targets: Vec<_> = report
                .edges
                .iter()
                .filter(|edge| edge.from == from)
                .map(|edge| edge.to.as_str())
                .collect();
            let unmatched = job == "b" && matches!(name, "filtered" | "dead");
            let expected = if unmatched || name == "opaque" {
                vec![]
            } else if name == "dead" {
                vec!["workers.ts"]
            } else {
                vec!["real.ts"]
            };
            assert_eq!(targets, expected, "{from}: {:?}", report.diagnostics);
            assert_eq!(
                report
                    .check
                    .iter()
                    .any(|finding| finding.kind == "unmatched-producer"
                        && finding.queue_name.as_deref() == Some(name)
                        && finding.job.as_deref() == Some(job)),
                unmatched,
                "{from}"
            );
        }
    }
    let notes: Vec<_> = report
        .diagnostics
        .iter()
        .map(|note| (note.line, note.kind))
        .collect();
    assert_eq!(
        notes,
        [
            (12, DiagnosticKind::ProcessorWarning),
            (12, DiagnosticKind::CheckAbstention)
        ]
    );
}

#[test]
fn file_processors_and_nested_dispatch_keep_only_proven_edges() {
    let report = analyze_project(&fixture("processor-scope"), None, &[]).unwrap();
    for (queue, targets) in [
        ("single", &["direct.js"][..]),
        ("choice", &["direct.js", "wrapped.js"]),
        ("either", &["named.js", "object.js"]),
        ("fallback", &["named.js", "wrapped.js"]),
        ("mixed", &[]),
        ("callback", &["callback.ts"]),
        ("unused", &["unused.ts"]),
        ("called", &["called.ts"]),
        ("shadow", &["shadow.ts"]),
        ("pair", &["callback.ts", "unused.ts"]),
        ("declared", &["helpers.ts"]),
        ("bound", &["helpers.ts"]),
        ("unrelated", &["helpers.ts"]),
        ("hybrid", &[]),
        ("indirect", &[]),
        ("changed", &[]),
        ("inline", &["workers.ts"]),
    ] {
        let edges = |job: &str| {
            let from = format!("{queue}Queue.ts#{job}");
            report
                .edges
                .iter()
                .filter(|edge| edge.from == from)
                .map(|edge| edge.to.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(edges("sync"), targets, "{queue}");
        assert!(edges("import").is_empty(), "{queue}");
        let unmatched = report
            .check
            .iter()
            .filter(|row| row.queue_name.as_deref() == Some(queue))
            .map(|row| (row.kind.as_str(), row.job.as_deref()))
            .collect::<Vec<_>>();
        if matches!(
            queue,
            "single"
                | "choice"
                | "either"
                | "fallback"
                | "called"
                | "declared"
                | "bound"
                | "unrelated"
        ) {
            assert_eq!(
                unmatched,
                [("unmatched-producer", Some("import"))],
                "{queue}"
            );
        } else {
            assert!(unmatched.is_empty(), "{queue}");
        }
    }
    let warnings = report
        .diagnostics
        .iter()
        .filter(|note| note.kind == DiagnosticKind::ProcessorWarning)
        .map(|note| note.line)
        .collect::<Vec<_>>();
    assert_eq!(warnings, [11, 12, 13, 15, 16, 21, 22, 23, 24]);
}

#[test]
fn exported_factories_keep_their_arguments_out_of_inline_dispatch() {
    let report = analyze_project(&fixture("processor-ownership"), None, &[]).unwrap();
    for (queue, target) in [
        ("config", "workers.ts"),
        ("deps", "workers.ts"),
        ("filter", "workers.ts"),
        ("boot", "boot.js"),
        ("alias", "alias.ts"),
    ] {
        for job in ["sync", "import"] {
            let from = format!("{queue}Queue.ts#{job}");
            let matched = report
                .edges
                .iter()
                .any(|edge| edge.from == from && edge.to == target);
            assert_eq!(matched, queue != "filter" || job == "sync", "{from}");
        }
    }
    let findings: BTreeSet<_> = report
        .check
        .iter()
        .map(|row| {
            (
                row.queue_name.as_deref(),
                row.kind.as_str(),
                row.job.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        findings,
        ["filter", "plain", "stable"]
            .map(|name| { (Some(name), "unmatched-producer", Some("import")) })
            .into()
    );
}

#[test]
fn changed_exports_cannot_supply_the_original_callable_filters() {
    let report = analyze_project(&fixture("processor-ownership"), None, &[]).unwrap();
    let notes: Vec<_> = report
        .diagnostics
        .iter()
        .map(|note| (note.line, note.kind))
        .collect();
    let expected: Vec<_> = [22, 23, 24]
        .into_iter()
        .flat_map(|line| {
            [
                (line, DiagnosticKind::ProcessorWarning),
                (line, DiagnosticKind::CheckAbstention),
            ]
        })
        .collect();
    assert_eq!(notes, expected);
    for queue in ["overridden", "replaced", "swapped", "stable", "plain"] {
        let jobs: Vec<_> = report
            .edges
            .iter()
            .filter_map(|edge| edge.from.strip_prefix(&format!("{queue}Queue.ts#")))
            .collect();
        if matches!(queue, "plain" | "stable") {
            assert_eq!(jobs, ["sync"], "{queue}");
        } else {
            assert!(jobs.is_empty(), "{queue}: {jobs:?}");
        }
    }
}
