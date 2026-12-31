use super::common::{analyze_project, fixture};
use no_mistakes_queue_engine::ProjectReport;

fn mixed<'a>(report: &'a ProjectReport, queue: &str) -> Vec<&'a str> {
    report
        .check
        .iter()
        .filter(|f| f.kind == "mixed-priority" && f.queue_name.as_deref() == Some(queue))
        .filter_map(|f| f.job.as_deref())
        .collect()
}

#[test]
fn named_conditional_arms_keep_the_queue_in_the_mix() {
    let report = analyze_project(&fixture("glide-conditional-templates"), None, &[]).unwrap();
    for queue in ["inline", "locals", "halves"] {
        assert_eq!(mixed(&report, queue), ["plain"], "{queue}");
    }
    // The job link stays merely possible: no producer is unmatched for either arm.
    assert!(!report.check.iter().any(|f| f.kind == "unmatched-producer"));
    assert!(report
        .edges
        .iter()
        .any(|e| e.from.ends_with("#armA") && e.to.ends_with("mix.ts")));
}

#[test]
fn named_arm_with_an_opaque_arm_abstains() {
    let report = analyze_project(&fixture("glide-conditional-templates"), None, &[]).unwrap();
    assert!(mixed(&report, "opaques").is_empty());
}

#[test]
fn local_template_name_is_read_where_it_is_declared() {
    let report = analyze_project(&fixture("glide-template-scope"), None, &[]).unwrap();
    let jobs: Vec<_> = report
        .producers
        .iter()
        .filter(|p| p.queue_name.as_deref() == Some("gems"))
        .filter_map(|p| p.job.as_deref())
        .collect();
    assert!(jobs.contains(&"ruby"), "{jobs:?}");
    assert!(!jobs.contains(&"jade"), "{jobs:?}");
}

#[test]
fn local_template_priority_is_read_where_it_is_declared() {
    let report = analyze_project(&fixture("glide-template-scope"), None, &[]).unwrap();
    assert_eq!(mixed(&report, "tiers"), ["plain", "ranked"]);
}
