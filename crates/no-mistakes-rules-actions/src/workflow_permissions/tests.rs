use super::*;

fn parse(yaml: &str) -> PermissionSpec {
    let value: Value = serde_yaml::from_str(yaml).unwrap();
    parse_permission_spec(Some(&value))
}

#[test]
fn parse_permission_spec_covers_shorthand_mapping_and_invalid_forms() {
    assert_eq!(parse_permission_spec(None), PermissionSpec::Unspecified);
    assert_eq!(parse("null"), PermissionSpec::Unspecified);
    assert_eq!(parse("[contents]"), PermissionSpec::Unspecified);
    assert_eq!(parse("read-all"), PermissionSpec::ReadAll);
    assert_eq!(parse("write-all"), PermissionSpec::WriteAll);
    assert_eq!(parse("none"), PermissionSpec::Empty);
    assert_eq!(parse("{}"), PermissionSpec::Empty);
    assert_eq!(
        parse("contents: read\nissues: write\npages: none\nbad: custom\n1: read\n"),
        PermissionSpec::Map(BTreeMap::from([
            ("contents".to_string(), PermissionLevel::Read),
            ("issues".to_string(), PermissionLevel::Write),
            ("pages".to_string(), PermissionLevel::None),
        ]))
    );
}

#[test]
fn effective_permissions_prioritize_job_over_workflow_and_defaults() {
    let workflow = PermissionSpec::Map(BTreeMap::from([(
        "issues".to_string(),
        PermissionLevel::Write,
    )]));
    let job = PermissionSpec::ReadAll;

    let from_job = effective_permissions_from_specs(&workflow, &job);
    assert_eq!(from_job.source, PermissionSource::Job);
    assert!(!from_job.assumed_default);
    assert_eq!(from_job.scopes.get("issues"), Some(&PermissionLevel::Read));

    let from_workflow = effective_permissions_from_specs(&workflow, &PermissionSpec::Unspecified);
    assert_eq!(from_workflow.source, PermissionSource::Workflow);
    assert!(!from_workflow.assumed_default);
    assert_eq!(
        from_workflow.scopes.get("issues"),
        Some(&PermissionLevel::Write)
    );

    let from_default = effective_permissions_from_specs(
        &PermissionSpec::Unspecified,
        &PermissionSpec::Unspecified,
    );
    assert_eq!(from_default.source, PermissionSource::Default);
    assert!(from_default.assumed_default);
    assert_eq!(
        from_default.scopes.get("contents"),
        Some(&PermissionLevel::Read)
    );
}
