use crate::common::{analyze_project, fixture};

#[test]
fn member_fields_follow_owners_and_barrels() {
    let report = analyze_project(&fixture("glide-member-receivers"), None, &[]).unwrap();
    let mut producers = report
        .producers
        .iter()
        .map(|site| {
            (
                site.job.as_deref().unwrap_or("?"),
                site.queue_name.as_deref(),
            )
        })
        .collect::<Vec<_>>();
    producers.sort();
    assert_eq!(
        producers,
        [
            ("default-instance", Some("outbox")),
            ("dynamic", None),
            ("instance-send", Some("instance")),
            ("letter", Some("mail")),
            ("local", Some("outbox")),
            ("local-dynamic", None),
            ("local-flow", Some("audit")),
            ("namespace-default", Some("outbox")),
            ("namespace-queue", Some("mail")),
            ("nested-namespace", Some("mail")),
            ("orders.created", Some("orders")),
            ("orders.updated", Some("orders")),
            ("parent", Some("audit")),
            ("re-exported", Some("outbox")),
            ("record", Some("audit")),
            ("send", Some("outbox")),
            ("static-send", Some("static")),
        ]
    );
    let mut unknown = report
        .diagnostics
        .iter()
        .filter(|d| d.message == "dynamic or unresolved queue producer")
        .map(|d| (d.file.as_str(), d.line))
        .collect::<Vec<_>>();
    unknown.sort_unstable();
    assert_eq!(unknown, [("src/other.ts", 10), ("src/use.ts", 8)]);
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|d| d.message.contains("multiple definition files")),
        "{:?}",
        report.diagnostics
    );
    assert_eq!(report.workers.len(), 6);
    assert!(
        report
            .workers
            .iter()
            .all(|worker| worker.queue_name.is_some()),
        "{:?}",
        report.workers
    );
}

#[test]
fn member_fields_report_missing_worker() {
    let report = analyze_project(&fixture("glide-member-unmatched"), None, &[]).unwrap();
    assert!(
        report
            .check
            .iter()
            .any(|row| row.kind == "unmatched-producer" && row.job.as_deref() == Some("send")),
        "{:?}",
        report.check
    );
}

#[test]
fn namespace_and_field_reads_keep_the_defining_files_defaults() {
    let report = analyze_project(&fixture("namespace-enqueue"), None, &[]).unwrap();
    let nested = report
        .check
        .iter()
        .filter(|row| row.job.as_deref() == Some("sent-nested"))
        .collect::<Vec<_>>();
    assert_eq!(nested.len(), 2, "{nested:?}");
    assert!(nested
        .iter()
        .all(|row| row.queue_file.as_deref() == Some("src/warehouse.ts")));

    let fields = analyze_project(&fixture("member-defaults"), None, &[]).unwrap();
    let missing = fields
        .check
        .iter()
        .filter(|row| row.kind == "missing-job-option")
        .map(|row| (row.job.as_deref(), row.queue_file.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(missing, [(Some("without-default"), Some("owner.ts"))]);
}
