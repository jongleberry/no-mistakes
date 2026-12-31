use super::{runs_serially, AnalyzeReportRequest};
use serde_json::json;

#[test]
fn test_plans_share_the_serial_task_while_other_reports_stay_parallel() {
    let requests: Vec<AnalyzeReportRequest> = serde_json::from_value(json!([
        {"type": "dependents", "files": ["src/lib.ts"]},
        {"type": "testsPlan", "framework": "vitest"},
        {"type": "testsPlan", "framework": "playwright"},
        {"type": "impactedChecks"}
    ]))
    .unwrap();

    assert_eq!(
        requests.iter().map(runs_serially).collect::<Vec<_>>(),
        [false, true, true, false]
    );
}
