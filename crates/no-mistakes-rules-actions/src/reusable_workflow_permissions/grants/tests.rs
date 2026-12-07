use super::*;

fn yaml(input: &str) -> Value {
    serde_yaml::from_str(input).unwrap()
}

#[test]
fn effective_rejects_merge_keys_and_non_static_permissions() {
    let job_merge = yaml("\"<<\": {}\nruns-on: ubuntu-latest\n");
    assert_eq!(
        effective(&yaml("permissions: read-all"), &job_merge),
        Err("job merge may supply permissions")
    );
    let wf_merge = yaml("\"<<\": {}\njobs: {}\n");
    assert_eq!(
        effective(&wf_merge, &yaml("runs-on: ubuntu-latest")),
        Err("workflow merge may supply permissions")
    );
    for bad in [
        "permissions: invalid-shorthand",
        "permissions:\n  1: read",
        "permissions:\n  unknown-scope: read",
        "permissions:\n  contents: admin",
        "permissions:\n  - contents",
    ] {
        assert_eq!(
            effective(&yaml(bad), &yaml("runs-on: ubuntu-latest")),
            Err("permissions are not fully static")
        );
    }
    assert_eq!(effective(&yaml("{}"), &yaml("{}")), Ok(None));
}

#[test]
fn requests_validates_triggers_jobs_and_aggregates_highest_levels() {
    for (doc, err) in [
        (
            "on: push\njobs: {}",
            "called workflow does not declare workflow_call",
        ),
        (
            "on: workflow_call\njobs: []",
            "called workflow jobs are not a mapping",
        ),
        (
            "on:\n  - workflow_call\njobs:\n  \"<<\": {}",
            "called workflow merge may supply jobs",
        ),
        (
            "on:\n  workflow_call: {}\njobs:\n  a: scalar",
            "called workflow job is not a mapping",
        ),
    ] {
        assert_eq!(requests(&yaml(doc)), Err(err));
    }

    let callee = yaml(
        "on: [push, workflow_call]\npermissions:\n  contents: read\n  issues: none\njobs:\n  a:\n    runs-on: ubuntu-latest\n  b:\n    permissions:\n      contents: write\n      packages: none\n",
    );
    assert_eq!(
        requests(&callee).unwrap(),
        Grants::from([("contents".to_string(), PermissionLevel::Write)])
    );
}

#[test]
fn missing_scopes_checks_read_write_and_none_levels() {
    let available = Grants::from([
        ("contents".to_string(), PermissionLevel::Read),
        ("packages".to_string(), PermissionLevel::Write),
        ("issues".to_string(), PermissionLevel::None),
    ]);
    let requested = Grants::from([
        ("contents".to_string(), PermissionLevel::Write),
        ("packages".to_string(), PermissionLevel::Read),
        ("issues".to_string(), PermissionLevel::Read),
        ("checks".to_string(), PermissionLevel::Read),
        ("pages".to_string(), PermissionLevel::None),
    ]);
    assert_eq!(
        missing_scopes(&available, requested),
        vec![
            "checks: read".to_string(),
            "contents: write".to_string(),
            "issues: read".to_string(),
        ]
    );
}
