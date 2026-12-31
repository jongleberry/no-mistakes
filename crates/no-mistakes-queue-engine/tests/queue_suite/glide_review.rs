use super::common::{analyze_project, fixture};

#[test]
fn commonjs_libraries() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    let jobs: Vec<_> = report
        .producers
        .iter()
        .filter(|p| p.file.ends_with("common.cjs"))
        .map(|p| (p.queue_name.as_deref(), p.job.as_deref()))
        .collect();
    assert_eq!(
        jobs,
        [("alpha", "first"), ("beta", "second"), ("gamma", "third")]
            .map(|(q, j)| (Some(q), Some(j)))
    );
}

#[test]
fn unknown_library_warns() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.file.ends_with("unknown.ts")
                && d.message.contains("unresolved queue producer"))
            .count(),
        4
    );
}

#[test]
fn worker_cycle() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    assert!(report.check.iter().any(|f| f.kind == "queue-cycle"));
}

#[test]
fn spread_is_not_definite() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    let unmatched = |name| {
        report
            .check
            .iter()
            .any(|f| f.kind == "unmatched-producer" && f.job.as_deref() == Some(name))
    };
    assert!(unmatched("certain"));
    assert!(unmatched("certainChild"));
    for job in ["spreadChild", "computedChild", "maybeMissing"] {
        assert!(!unmatched(job), "{job}");
    }
    assert!(!unmatched("possible"));
    assert!(report
        .edges
        .iter()
        .any(|e| e.from.ends_with("#reachable") && e.to.ends_with("receive.ts")));
    assert!(report
        .check
        .iter()
        .any(|f| f.kind == "unmatched-worker-unresolved-producers"
            && f.job.as_deref() == Some("reachable")));
}

#[test]
fn wrapped_children() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    assert!(report
        .producers
        .iter()
        .any(|p| p.job.as_deref() == Some("wrapped")));
}

#[test]
fn namespace_and_possible_links() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    for name in ["nestedLink", "maybeTimer", "timer", "wait"] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{name}")) && e.to.ends_with("receive.ts")),
            "{name}"
        );
        assert_eq!(
            report
                .check
                .iter()
                .any(|f| f.kind == "unmatched-worker-unresolved-producers"
                    && f.job.as_deref() == Some(name)),
            matches!(name, "nestedLink" | "maybeTimer"),
            "{name}"
        );
    }
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file.ends_with("wrapped.ts")
                && d.message.contains("unresolved queue producer"))
    );
}
