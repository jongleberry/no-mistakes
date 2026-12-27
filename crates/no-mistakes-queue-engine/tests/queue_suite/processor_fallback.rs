use super::common::{analyze_project, fixture};

#[test]
fn uncertain_dispatch_keeps_only_proven_workers_and_explains_abstention() {
    let report = analyze_project(&fixture("dispatch-escape"), None, &[]).unwrap();
    assert!(report.check.is_empty());
    let handled: Vec<_> = report
        .edges
        .iter()
        .filter(|edge| edge.to == "processor.ts")
        .map(|edge| edge.from.as_str())
        .collect();
    assert_eq!(handled, ["jobs.ts#send"]);
    assert!(report
        .diagnostics
        .iter()
        .any(|note| note.message.contains("unmatched-producer was not judged")));
}

#[test]
fn other_names_reach_only_processing_fallbacks() {
    let report = analyze_project(&fixture("dispatch-fallback"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 20);
    assert!(
        report
            .diagnostics
            .iter()
            .all(|d| matches!(d.file.as_str(), "literal-escape.ts" | "unknown.ts")),
        "{:?}",
        report.diagnostics
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.file == "unknown.ts" && d.message.contains("not judged")));
    let invoices: Vec<_> = report
        .edges
        .iter()
        .filter(|edge| edge.from.ends_with("#invoice"))
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect();
    assert_eq!(
        invoices,
        [
            ("alternative.ts#invoice", "handler.ts"),
            ("control.ts#invoice", "control.ts")
        ]
    );
    for worker in &report.workers {
        let name = worker.queue_name.as_deref().unwrap();
        if matches!(name, "alternative" | "unknown" | "control") {
            assert!(
                !report
                    .check
                    .iter()
                    .any(|row| row.queue_name == worker.queue_name),
                "{name}"
            );
            continue;
        }
        let all = matches!(
            name,
            "literal-common"
                | "literal-fallthrough"
                | "literal-default-handle"
                | "import-else-handle"
        );
        let escape = name == "literal-escape";
        let chain = name.ends_with("chain") || name.starts_with("import-else");
        for job in ["send-email", "send-digest", "send-invoice"] {
            let handled = all || job == "send-email" || (chain && job == "send-digest");
            let node = format!("{name}.ts#{job}");
            assert_eq!(
                report.edges.iter().filter(|edge| edge.from == node).count(),
                usize::from(handled),
                "{node}"
            );
            assert_eq!(
                report
                    .check
                    .iter()
                    .any(|row| row.queue_name == worker.queue_name
                        && row.job.as_deref() == Some(job)
                        && row.kind == "unmatched-producer"),
                !handled && !escape,
                "{node}"
            );
        }
    }
}
