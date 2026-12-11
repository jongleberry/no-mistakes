use super::write_check_yml;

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
