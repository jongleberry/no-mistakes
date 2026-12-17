use super::family::family_of;
use super::options::{compile_options, UsesMatch};
use super::{selector_file, Options, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

#[test]
fn rule_id_and_selector_file_are_stable() {
    assert_eq!(RULE_ID, "github-actions-step-timeouts");
    assert_eq!(
        selector_file(".github/workflows/ci.yml#build#1"),
        Some(".github/workflows/ci.yml")
    );
    assert_eq!(selector_file(".github/workflows/ci.yml#build#"), None);
    assert_eq!(selector_file(".github/workflows/ci.yml##1"), None);
    assert_eq!(selector_file("not-yaml.txt#build#1"), None);
}

#[test]
fn action_caps_validate_compile_options() {
    for options in [
        "actionCaps: [{uses: '', maxMinutes: 5}]",
        "actionCaps: [{uses: '${{ inputs.action }}', maxMinutes: 5}]",
        "actionCaps: [{uses: 'actions/setup-node', maxMinutes: 0}]",
        "actionCaps: [{uses: 'actions/setup-node', maxMinutes: 361}]",
        "actionCaps: [{uses: 'Actions/Setup-Node@v4', maxMinutes: 5}, {uses: 'actions/setup-node@v5', maxMinutes: 3}]",
        "onlyConfiguredActions: true",
        "unknownField: 1",
    ] {
        let parsed: Result<Options, _> = serde_yaml::from_str(options);
        let ok = parsed.is_ok_and(|opts| {
            compile_options(opts, Unanalyzable::Advise, false).is_ok()
        });
        assert!(!ok, "expected config error for `{options}`");
    }
}

#[test]
fn match_action_cap_handles_numeric_and_empty_uses() {
    let compiled = compile_options(
        serde_yaml::from_str("actionCaps: [{uses: 'actions/setup-node', maxMinutes: 5}]").unwrap(),
        Unanalyzable::Advise,
        false,
    )
    .unwrap();
    let num_uses: serde_yaml::Mapping = serde_yaml::from_str("uses: 42").unwrap();
    assert!(matches!(
        compiled.match_action_cap(&num_uses),
        UsesMatch::Dynamic { .. }
    ));
    let empty_uses: serde_yaml::Mapping = serde_yaml::from_str("uses: ''").unwrap();
    assert!(matches!(
        compiled.match_action_cap(&empty_uses),
        UsesMatch::None
    ));
}

#[test]
fn family_of_strips_remote_ref_before_trailing_slashes_and_keeps_local_at() {
    assert_eq!(
        family_of("Actions/Checkout//@v4").as_deref(),
        Some("actions/checkout")
    );
    assert_eq!(
        family_of("Owner/Repo/SubPath//@v1").as_deref(),
        Some("owner/repo/SubPath")
    );
    assert_eq!(
        family_of("./.github/actions/setup@v1/").as_deref(),
        Some("./.github/actions/setup@v1")
    );
}
