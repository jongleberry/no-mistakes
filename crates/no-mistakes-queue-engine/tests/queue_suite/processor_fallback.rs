use super::common::{analyze_project, fixture};

#[test]
fn processor_fallback_uses_only_reachable_work_and_selected_exports() {
    let report = analyze_project(&fixture("dispatch-fallback"), None, &[]).unwrap();
    for (name, processor, handles_b) in [
        ("jobs", "workers.ts", true),
        ("common", "workers.ts", true),
        ("afterBreak", "workers.ts", true),
        ("noDefault", "workers.ts", true),
        ("logged", "workers.ts", false),
        ("otherwise", "workers.ts", true),
        ("importedFallback", "real.ts", true),
        ("fallthrough", "workers.ts", true),
        ("reject", "workers.ts", false),
        ("ignore", "workers.ts", false),
        ("inert", "workers.ts", false),
        ("early", "workers.ts", false),
        ("unknown", "workers.ts", false),
        ("named", "real.ts", true),
        ("defaulted", "real.ts", true),
        ("filtered", "real.ts", false),
        ("barrel", "real.ts", true),
        ("choice", "real.ts", true),
        ("dead", "workers.ts", false),
    ] {
        for job in ["a", "b"] {
            let from = format!("{name}.ts#{job}");
            let targets: Vec<_> = report
                .edges
                .iter()
                .filter(|edge| edge.from == from)
                .map(|edge| edge.to.as_str())
                .collect();
            let handled = job == "a" || handles_b;
            let expected = if handled { vec![processor] } else { vec![] };
            assert_eq!(targets, expected, "{from}: {:?}", report.diagnostics);
            let unmatched = report.check.iter().any(|finding| {
                finding.kind == "unmatched-producer"
                    && finding.queue_file.as_deref() == Some(&format!("{name}.ts"))
                    && finding.job.as_deref() == Some(job)
            });
            assert_eq!(unmatched, !handled && name != "unknown", "{from}");
        }
    }
    assert_eq!(report.diagnostics.len(), 1, "{:#?}", report.diagnostics);
    assert_eq!(report.diagnostics[0].line, 11);
    assert!(report.diagnostics[0]
        .message
        .contains("cannot determine job dispatch"));
}
