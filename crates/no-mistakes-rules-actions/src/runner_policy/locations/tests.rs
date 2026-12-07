use super::WorkflowLocations;
use crate::yaml_document::Document;

#[test]
fn action_location_uses_step_line_when_uses_is_absent() {
    let root = crate::runner_policy::tests::fixture_root().join("services/actions.yml");
    let source = std::fs::read_to_string(root).unwrap();
    let doc = Document::parse_with_scalars(&source).unwrap();
    let job = doc.field(doc.roots()[0], "mixed_case").unwrap();
    let steps_id = doc.field(job, "steps").unwrap();
    let steps = doc.sequence(steps_id).unwrap();
    assert_eq!(
        WorkflowLocations::step_uses_line(&doc, job, steps_id, steps[0]),
        3
    );
    assert_eq!(
        WorkflowLocations::step_uses_line(&doc, job, steps_id, steps[4]),
        7
    );
}

#[test]
fn malformed_yaml_returns_default_line_locations() {
    let locs = WorkflowLocations::collect(":\n  - [");
    assert_eq!(locs.job_line("missing"), 1);
    assert_eq!(locs.runs_on_line("missing"), 1);
    assert_eq!(locs.services_line("missing"), 1);
}
