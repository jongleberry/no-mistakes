#[test]
fn go_edges_are_the_same_with_and_without_a_test_correspondence_rule() {
    let root = category_fixture("codebase-analysis", "go-exported-names");
    let dependents = json!({ "type": "dependents", "files": ["names/names.go"] });
    let files = |config: &str, reports: Value| {
        let request = json!({ "root": root, "config": config, "reports": reports });
        let output = analyze_project_json_impl(crate::options::test_json_arg(request.to_string()))
            .unwrap();
        let report = report_results(&output).pop().unwrap();
        report["files"].clone()
    };

    let without_rule = files(".no-mistakes.yml", json!([dependents]));
    let with_rule = files("correspondence.yml", json!([{ "type": "check" }, dependents]));

    assert_eq!(with_rule, without_rule);
    for user in ["names/first.go", "names/second.go", "names/upper.go"] {
        let found = without_rule.to_string().contains(user);
        assert!(found, "{user} uses a name of names.go: {without_rule}");
    }
    assert!(!without_rule.to_string().contains("names/field.go"));
}
