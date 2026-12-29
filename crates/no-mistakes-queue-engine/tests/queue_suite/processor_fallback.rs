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

#[test]
fn fallback_payload_reads_rejection_and_uncertainty_agree_across_dispatch_forms() {
    let report = analyze_project(&fixture("dispatch-data"), None, &[]).unwrap();
    for mode in ["common", "else", "default"] {
        for shape in [
            "debug",
            "result",
            "attempt",
            "field",
            "alias",
            "spread",
            "loop",
            "destructure",
            "optional",
            "reject",
            "metadata",
            "stop",
            "conditional",
            "short-circuit",
            "payload-guard",
            "wrapped-guard",
            "nested-guard",
            "guarded-data",
            "if-guard",
            "cached-or",
            "cached-nullish",
            "guard-call",
            "deferred",
            "union",
            "finally",
            "ternary",
        ] {
            let name = format!("{mode}-{shape}");
            let file = format!("{name}.ts");
            let rejected = matches!(shape, "reject" | "metadata" | "stop" | "deferred" | "union");
            let uncertain = matches!(
                shape,
                "conditional"
                    | "short-circuit"
                    | "ternary"
                    | "payload-guard"
                    | "wrapped-guard"
                    | "nested-guard"
                    | "guarded-data"
                    | "if-guard"
            );
            for job in ["send", "invoice"] {
                let node = format!("{file}#{job}");
                assert_eq!(
                    report
                        .edges
                        .iter()
                        .filter(|e| e.from == node && e.to == file)
                        .count(),
                    usize::from(job == "send" || !(rejected || uncertain)),
                    "{node}"
                );
                assert_eq!(
                    report.check.iter().any(|f| f.file == file
                        && f.job.as_deref() == Some(job)
                        && f.kind == "unmatched-producer"),
                    rejected && job == "invoice",
                    "{node}"
                );
            }
            assert_eq!(
                report
                    .diagnostics
                    .iter()
                    .any(|d| d.file == file && d.message.contains("not judged")),
                uncertain,
                "{file}"
            );
        }
    }
}

#[test]
fn processor_work_is_independent_of_name_source_and_parameter_form() {
    let report = analyze_project(&fixture("dispatch-work"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 200);
    for worker in &report.workers {
        let queue = worker.queue_name.as_deref().unwrap();
        let (group, shape) = queue.rsplit_once('-').unwrap();
        let external = group.contains("-external-") || group.contains("-destructured-");
        let file = format!("{group}.ts");
        let target = if external {
            format!("{queue}.ts")
        } else {
            file.clone()
        };
        let job = format!("invoice-{shape}");
        let node = format!("{file}#{job}");
        let rejected = matches!(shape, "stop" | "log" | "throw" | "prepare" | "test");
        let uncertain = matches!(shape, "conditional" | "opaque");
        assert!(
            report
                .edges
                .iter()
                .any(|edge| edge.from == format!("{file}#send") && edge.to == target),
            "{queue}"
        );
        assert_eq!(
            report
                .edges
                .iter()
                .any(|edge| edge.from == node && edge.to == target),
            !rejected && !uncertain,
            "{queue}"
        );
        assert_eq!(
            report
                .check
                .iter()
                .any(|row| row.queue_name == worker.queue_name
                    && row.job.as_deref() == Some(&job)
                    && row.kind == "unmatched-producer"),
            rejected,
            "{queue}"
        );
        assert_eq!(
            report.diagnostics.iter().any(|note| note.file == file
                && note.line == worker.line
                && note.message.contains("not judged")),
            uncertain,
            "{queue}"
        );
    }
}

#[test]
fn fallback_evaluation_distinguishes_guaranteed_work_from_conditional_work() {
    let report = analyze_project(&fixture("dispatch-expressions"), None, &[]).unwrap();
    assert_eq!(report.workers.len(), 35);
    for worker in &report.workers {
        let name = worker.queue_name.as_deref().unwrap();
        let rejected = matches!(
            name,
            "function-value" | "guard-name" | "default-ignore" | "named-ignore"
        );
        let handled = matches!(
            name,
            "if-test"
                | "default-save"
                | "named-save"
                | "test"
                | "coalesce"
                | "or"
                | "both"
                | "tag"
                | "nested-test"
                | "unconditional"
        );
        let file = format!("{name}.ts");
        for job in ["send", "invoice"] {
            let node = format!("{file}#{job}");
            assert_eq!(
                report.edges.iter().any(|edge| edge.from == node),
                job == "send" || handled,
                "{node}"
            );
            assert_eq!(
                report.check.iter().any(|row| row.file == file
                    && row.job.as_deref() == Some(job)
                    && row.kind == "unmatched-producer"),
                job == "invoice" && rejected,
                "{node}"
            );
        }
        assert_eq!(
            report
                .diagnostics
                .iter()
                .any(|note| note.file == file && note.message.contains("not judged")),
            !handled && !rejected,
            "{name}"
        );
    }
}

#[test]
fn logging_and_status_updates_never_prove_fallback_work() {
    let report = analyze_project(&fixture("dispatch-logging"), None, &[]).unwrap();
    for position in ["before", "tail", "else", "default"] {
        let unmatched = [
            "known-whole",
            "active",
            "child-chain",
            "log",
            "this",
            "context",
            "child",
            "deep",
            "logger",
            "console",
            "trace",
            "debug",
            "fatal",
            "computed",
            "optional",
            "job",
            "progress",
            "clear",
            "state",
            "renamed",
            "bare",
            "empty",
        ];
        let ambiguous = [
            "alias",
            "application",
            "whole",
            "unknown",
            "unknown-job",
            "dynamic",
            "factory",
        ];
        let processing = [
            "unrelated",
            "save",
            "other",
            "status",
            "nested",
            "child-work",
            "job-work",
            "plain",
        ];
        for form in unmatched.into_iter().chain(ambiguous).chain(processing) {
            let file = format!("{position}-{form}.ts");
            let uncertain = ambiguous.contains(&form);
            let handled = processing.contains(&form);
            for job in ["send", "invoice"] {
                let node = format!("{file}#{job}");
                assert_eq!(
                    report
                        .edges
                        .iter()
                        .any(|edge| edge.from == node && edge.to == file),
                    job == "send" || handled,
                    "{node}"
                );
                assert_eq!(
                    report.check.iter().any(|row| row.file == file
                        && row.job.as_deref() == Some(job)
                        && row.kind == "unmatched-producer"),
                    job == "invoice" && !handled && !uncertain,
                    "{node}"
                );
            }
            assert_eq!(
                report
                    .diagnostics
                    .iter()
                    .any(|note| note.file == file && note.message.contains("not judged")),
                uncertain,
                "{file}"
            );
        }
    }
}
