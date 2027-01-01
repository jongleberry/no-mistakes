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
            ("dynamic", None),
            ("instance-send", Some("instance")),
            ("letter", Some("mail")),
            ("local", Some("outbox")),
            ("orders.created", Some("orders")),
            ("parent", Some("audit")),
            ("record", Some("audit")),
            ("send", Some("outbox")),
            ("static-send", Some("static")),
        ]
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
