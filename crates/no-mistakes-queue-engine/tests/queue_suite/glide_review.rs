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

#[test]
fn flow_audit_mutations_preserve_only_possible_links() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    for job in [
        "initial",
        "computed",
        "assigned",
        "deleted",
        "reassigned",
        "aliased",
        "nestedMutation",
    ] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{job}")) && e.to.ends_with("press.ts")),
            "edge {job}"
        );
        assert!(
            report
                .check
                .iter()
                .any(|f| f.kind == "unmatched-worker-unresolved-producers"
                    && f.job.as_deref() == Some(job)),
            "worker {job}"
        );
    }
    assert!(report
        .check
        .iter()
        .any(|f| f.kind == "unmatched-producer" && f.job.as_deref() == Some("restored")));
    assert!(report
        .check
        .iter()
        .any(|f| f.kind == "unmatched-producer" && f.job.as_deref() == Some("original")));
    assert!(!report.check.iter().any(|f| f.kind == "unmatched-producer"
        && matches!(f.job.as_deref(), Some("stale" | "oldQueue" | "obsolete"))));
}

#[test]
fn flow_audit_shared_children_upgrade_to_definite() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    for (name, count) in [("shared", 1), ("branch", 2), ("literal", 2), ("layer", 1)] {
        assert_eq!(
            report
                .producers
                .iter()
                .filter(|p| p.job.as_deref() == Some(name))
                .count(),
            count,
            "{name}"
        );
    }
    assert!(!report
        .check
        .iter()
        .any(|f| f.job.as_deref() == Some("shared")));
}

#[test]
fn flow_audit_unknown_children_warn() {
    let report = analyze_project(&fixture("glide-review"), None, &[]).unwrap();
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.file.ends_with("opaque.ts")
                && d.message.contains("unresolved queue producer"))
            .count(),
        4
    );
}

#[test]
fn final_shutdown_and_reassigned_receivers() {
    let report = analyze_project(&fixture("glide-final"), None, &[]).unwrap();
    for job in [
        "send", "cleanup", "moved", "wait", "timer", "flow", "nested",
    ] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{job}")) && e.to.ends_with("mail.ts")),
            "{job}"
        );
        assert_eq!(
            report
                .check
                .iter()
                .any(|f| f.kind == "unmatched-worker-unresolved-producers"
                    && f.job.as_deref() == Some(job)),
            !matches!(job, "send" | "cleanup"),
            "{job}"
        );
    }
}

#[test]
fn final_unknown_children_only_where_possible() {
    let report = analyze_project(&fixture("glide-final"), None, &[]).unwrap();
    let mut lines: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.file.ends_with("children.ts") && d.message.contains("unresolved queue producer")
        })
        .map(|d| d.line)
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [3, 4, 5, 6]);
}

#[test]
fn final_ambiguous_spreads_retain_both_paths() {
    let report = analyze_project(&fixture("glide-final"), None, &[]).unwrap();
    for job in ["actual", "other", "fallback", "routed", "older", "newer"] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{job}")) && e.to.ends_with("mail.ts")),
            "{job}"
        );
        assert!(
            report
                .check
                .iter()
                .any(|f| f.kind == "unmatched-worker-unresolved-producers"
                    && f.job.as_deref() == Some(job)),
            "{job}"
        );
    }
    assert!(report
        .edges
        .iter()
        .any(|e| e.from.ends_with("#routed") && e.to.ends_with("print.ts")));
}

#[test]
fn final_scheduler_priority_is_glide_only() {
    let report = analyze_project(&fixture("glide-final"), None, &[]).unwrap();
    let queues: Vec<_> = report
        .check
        .iter()
        .filter(|f| f.kind == "mixed-priority")
        .map(|f| f.queue_name.as_deref())
        .collect();
    assert_eq!(queues, [Some("glide"), Some("glide")]);
}

#[test]
fn conditional_empty_arms_preserve_definite_jobs() {
    let report = analyze_project(&fixture("glide-conditionals"), None, &[]).unwrap();
    for job in ["send", "child", "logical", "timer", "parent"] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{job}"))),
            "{job}"
        );
        assert!(
            !report.check.iter().any(|f| f.job.as_deref() == Some(job)),
            "{job}"
        );
    }
}

#[test]
fn conditional_overrides_preserve_possible_jobs() {
    let report = analyze_project(&fixture("glide-conditionals"), None, &[]).unwrap();
    for job in [
        "shadow", "imported", "old", "new", "route", "first", "second", "early", "late",
    ] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from.ends_with(&format!("#{job}")) && e.to.ends_with("mail.ts")),
            "{job}"
        );
        assert!(
            report
                .check
                .iter()
                .any(|f| f.kind == "unmatched-worker-unresolved-producers"
                    && f.job.as_deref() == Some(job)),
            "{job}"
        );
    }
    assert!(report
        .edges
        .iter()
        .any(|e| e.from.ends_with("#route") && e.to.ends_with("print.ts")));
}

#[test]
fn conditional_unreadable_children_warn_once() {
    let report = analyze_project(&fixture("glide-conditionals"), None, &[]).unwrap();
    let mut lines: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.file.ends_with("jobs.ts") && d.message.contains("unresolved queue producer"))
        .map(|d| d.line)
        .collect();
    lines.sort_unstable();
    assert!(!lines.iter().any(|line| *line <= 8), "{lines:?}");
    assert_eq!(
        lines.iter().filter(|line| **line == 17).count(),
        1,
        "{lines:?}"
    );
}

#[test]
fn glide_options_name_parity() {
    let report = analyze_project(&fixture("glide-options"), None, &[]).unwrap();
    assert_eq!(
        report
            .producers
            .iter()
            .filter(|p| p.file.ends_with("names-use.ts") && p.job.as_deref() == Some("quartz"))
            .count(),
        9
    );
    assert!(report
        .edges
        .iter()
        .any(|e| e.from.ends_with("#quartz") && e.to.ends_with("names-use.ts")));
}

#[test]
fn glide_options_templates() {
    let report = analyze_project(&fixture("glide-options"), None, &[]).unwrap();
    assert_eq!(
        report
            .producers
            .iter()
            .filter(|p| p.file.ends_with("templates.ts") && p.job.as_deref() == Some("quartz"))
            .count(),
        2
    );
}

#[test]
fn glide_options_unresolved() {
    let report = analyze_project(&fixture("glide-options"), None, &[]).unwrap();
    assert_eq!(
        report
            .diagnostics
            .iter()
            .filter(|d| d.file.ends_with("templates.ts")
                && d.message.contains("unresolved queue producer"))
            .count(),
        2
    );
}

#[test]
fn glide_options_ordering() {
    let report = analyze_project(&fixture("glide-options"), None, &[]).unwrap();
    assert!(report
        .check
        .iter()
        .any(|f| f.kind == "single-flight-ordering"));
}

#[test]
fn glide_options_dedup() {
    let report = analyze_project(&fixture("glide-options"), None, &[]).unwrap();
    assert!(report.check.iter().any(|f| f.kind == "self-dedup-enqueue"));
}

fn template_mix(queue: &str) -> Vec<String> {
    let report = analyze_project(&fixture("glide-templates"), None, &[]).unwrap();
    let mut messages: Vec<_> = report
        .check
        .iter()
        .filter(|f| f.kind == "mixed-priority" && f.queue_name.as_deref() == Some(queue))
        .map(|f| f.message.clone())
        .collect();
    messages.sort();
    messages
}

#[test]
fn scheduler_local_template_priority_joins_the_mix() {
    let messages = template_mix("local");
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert!(messages
        .iter()
        .any(|m| m.contains("localRanked, priority 3")));
}

#[test]
fn scheduler_conditional_template_priority_joins_the_mix() {
    let messages = template_mix("branch");
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages.iter().any(|m| m.contains("sets priority 2")));
}

#[test]
fn scheduler_opaque_template_keeps_the_queue_unproven() {
    assert!(template_mix("open").is_empty());
}

#[test]
fn scheduler_spread_arguments_report_unresolved_producers() {
    let report = analyze_project(&fixture("glide-templates"), None, &[]).unwrap();
    let mut lines: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.file.ends_with("spread.ts") && d.message.contains("unresolved queue producer")
        })
        .map(|d| d.line)
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [5, 6, 7]);
}
