use super::{source_has_required_prop, GlobMatcher, Options};

#[test]
fn required_prop_and_glob_helpers_match_expected_inputs() {
    let opts = Options {
        required_props: vec!["data-track".to_string(), "aria-label".to_string()],
        ..Default::default()
    };

    assert!(source_has_required_prop(
        "<Card data-track=\"x\" />",
        &opts
    ));
    assert!(source_has_required_prop(
        "{'aria-label': label}",
        &opts
    ));
    assert!(!source_has_required_prop("<Card />", &opts));

    let patterns = vec!["./components/**/*.tsx".to_string()];
    let matcher = GlobMatcher::new(&patterns).unwrap();
    assert!(matcher.is_match("components/Card.tsx"));
    assert!(!matcher.is_match("stories/Card.stories.tsx"));

    let direct_child = vec!["components/ui/*.tsx".to_string()];
    let matcher = GlobMatcher::new(&direct_child).unwrap();
    assert!(matcher.is_match("components/ui/Button.tsx"));
    assert!(!matcher.is_match("components/ui/sidebar/Context.tsx"));

    let invalid = vec!["[".to_string()];
    let error = GlobMatcher::new(&invalid).unwrap_err().to_string();
    assert!(error.contains("invalid Storybook coverage glob"));
}
