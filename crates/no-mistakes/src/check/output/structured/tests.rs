use super::{write_check_flow, write_check_yml};

#[test]
fn azure_logging_command_delimiters_round_trip_through_json_and_yaml() {
    let report = serde_json::json!({
        "warnings": ["lead ##vso[task.logissue type=error]boom"],
        "rules": [{
            "file": "pipelines/##vso[task.setvariable]x.yml",
            "message": "detail ##vso[task.complete result=Failed]"
        }]
    });

    let mut json_bytes = Vec::new();
    write_check_flow(&mut json_bytes, &report).unwrap();
    let json = String::from_utf8(json_bytes).unwrap();
    assert!(!json.contains("##vso["), "{json}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&json).unwrap(),
        report
    );

    let mut yaml_bytes = Vec::new();
    write_check_yml(&mut yaml_bytes, &report).unwrap();
    let yaml = String::from_utf8(yaml_bytes).unwrap();
    assert!(!yaml.contains("##vso["), "{yaml}");
    assert_eq!(
        serde_yaml::from_str::<serde_json::Value>(&yaml).unwrap(),
        report
    );
}

#[test]
fn multiline_warning_round_trips_as_inert_yaml() {
    let fixture = include_str!("../../../../../../fixtures/check-output/multiline-warning.json");
    let report: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let mut output = Vec::new();
    write_check_yml(&mut output, &report).unwrap();
    let yaml = String::from_utf8(output).unwrap();
    assert!(yaml
        .lines()
        .all(|line| !line.trim_start().starts_with("::")));
    assert_eq!(
        serde_yaml::from_str::<serde_json::Value>(&yaml).unwrap(),
        report
    );
}
