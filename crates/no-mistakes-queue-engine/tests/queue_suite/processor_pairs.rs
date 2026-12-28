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
                        warnings.push(file.clone());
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
        .map(|d| {
            assert_eq!(d.kind, DiagnosticKind::ProcessorWarning);
            d.file
        })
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
