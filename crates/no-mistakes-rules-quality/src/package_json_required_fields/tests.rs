use super::*;

#[test]
fn package_json_required_fields_checks_only_requested_fields() {
    let manifest = serde_json::from_str(include_str!("../../../../test-cases/rules/package-json-required-fields/fixture/fail/packages/foo/package.json")).unwrap();
    let options = Options {
        require_scoped_name: true,
        private: Some(true),
        ..Default::default()
    };
    assert!(!Options::default().has_requirements());
    assert!(options.has_requirements());
    let findings = check_package(
        "package.json",
        Path::new("package.json"),
        &[],
        &options,
        &manifest,
        None,
    );
    assert_eq!(
        findings
            .iter()
            .map(|f| f.target.as_deref())
            .collect::<Vec<_>>(),
        [Some("name"), Some("private")]
    );
}
