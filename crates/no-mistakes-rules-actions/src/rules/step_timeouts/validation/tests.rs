use super::{validate_minutes, Options};

#[test]
fn action_caps_fail_before_analysis() {
    for yaml in [
        "onlyConfiguredActions: true",
        "actionCaps: [{uses: actions/setup-node, maxMinutes: 361}]",
        "actionCaps: [{uses: 'actions/*', maxMinutes: 5}]",
    ] {
        let opts: Options = serde_yaml::from_str(yaml).unwrap();
        assert!(validate_minutes(&opts).is_err(), "{yaml}");
    }
}
