use super::*;

#[test]
fn route_parameter_cardinality_distinguishes_empty_and_omitted() {
    let optional = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/optional-route-segments.tsv"
    ));
    let repeating = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/repeating-route-segments.tsv"
    ));
    for line in optional.lines().chain(repeating.lines()) {
        let [expected, reference, pattern] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        assert_eq!(matches(reference, pattern), expected == "true", "{line}");
    }
}

#[test]
fn exact_match() {
    assert!(matches("/api/v1/users", "/api/v1/users"));
}

#[test]
fn param_match() {
    assert!(matches("/api/v1/users/42", "/api/v1/users/:id"));
}

#[test]
fn param_does_not_match_empty_segment() {
    assert!(!matches("/", "/:id"));
}

#[test]
fn wildcard_match() {
    assert!(matches("/api/v1/anything", "/api/v1/*"));
}

#[test]
fn wildcard_requires_one_segment() {
    assert!(!matches("/api/v1", "/api/v1/*"));
}

#[test]
fn wildcard_does_not_match_empty_segment() {
    assert!(!matches("/", "/*"));
}

#[test]
fn wildcard_matches_multiple_segments() {
    assert!(matches("/api/v1/anything/nested", "/api/v1/*"));
}

#[test]
fn wildcard_matches_mid_pattern_segment() {
    assert!(matches("/api/v1/users", "/api/*/users"));
}

#[test]
fn wildcard_mid_pattern_matches_only_one_segment() {
    assert!(!matches("/api/v1/admin/users", "/api/*/users"));
}

#[test]
fn optional_wildcard_matches_zero_segments() {
    assert!(matches("/api/v1", "/api/v1/**"));
}

#[test]
fn optional_wildcard_matches_multiple_segments() {
    assert!(matches("/api/v1/anything/nested", "/api/v1/**"));
}

#[test]
fn length_mismatch() {
    assert!(!matches("/api/v1", "/api/v1/users"));
}

#[test]
fn query_stripped() {
    assert!(matches("/api/v1/users?foo=bar", "/api/v1/users"));
}

#[test]
fn fragment_stripped() {
    assert!(matches("/api/v1/users#section", "/api/v1/users"));
}

#[test]
fn trailing_slash_stripped() {
    assert!(matches("/api/v1/users/", "/api/v1/users"));
}

#[test]
fn root_slash_preserved() {
    assert!(matches("/", "/"));
}

#[test]
fn matches_any_reports_any_matching_pattern() {
    let patterns = vec!["/nope".to_string(), "/api/:id".to_string()];

    assert!(matches_any("/api/42", &patterns));
    assert!(!matches_any("/other", &patterns));
}

#[test]
fn double_star_matches_empty_reference_tail_only_when_final() {
    assert!(matches("/api", "/api/**"));
    assert!(!matches("/api", "/api/**/users"));
    assert!(matches("/api/v1/admin/users", "/api/**/users"));
}

#[test]
fn reference_wildcards_match_route_definition_segments() {
    assert!(matches("/crawler/*", "/crawler/:id"));
    assert!(matches("/files/*", "/files/*"));
    assert!(matches("/files/*", "/files/**"));
    assert!(matches("/communities/*/posts", "/communities/:slug/posts"));
    assert!(!matches("/users/*", "/users/settings"));
    assert!(!matches("/*/*/tags/*", "/reviews/:id/tags/:tagType"));
}

#[test]
fn trailing_reference_wildcard_matches_one_definition_segment() {
    assert!(matches("/crawler/*", "/crawler/:id"));
    assert!(!matches("/crawler/*", "/crawler/:id/edit"));
}

#[test]
fn trailing_reference_wildcard_branch_covers_dynamic_definition_shapes() {
    assert!(matches_segments(&["*"], &[":id"]));
    assert!(matches_segments(&["*", "posts"], &[":id", "posts"]));
    assert!(matches_segments(&["*", "posts"], &["*", "posts"]));
    assert!(matches_segments(&["*"], &["*"]));
    assert!(matches_segments(&["*"], &["**"]));
    assert!(!matches_segments(&["*"], &["settings"]));
    assert!(!matches_segments(&["*"], &[":id", "edit"]));
    assert!(matches_segments(&["**"], &["settings", "edit"]));
}

#[test]
fn reference_param_does_not_match_static_definition_segment() {
    assert!(!matches("/users/:param", "/users/settings"));
}

#[test]
fn reference_double_star_matches_definition_tail() {
    assert!(matches("/crawler/*/**", "/crawler/:id"));
    assert!(matches("/crawler/*/**", "/crawler/:id/edit"));
    assert!(!matches("/*/*/**", "/reviews/:id/tags/:tagType"));
}

#[test]
fn reference_double_star_matches_middle_definition_segments() {
    assert!(matches("/api/**/users", "/api/v1/admin/users"));
    assert!(!matches("/api/**/users", "/api/v1/admin/projects"));
}

#[test]
fn uuid_placeholders_preserve_the_surrounding_route() {
    for segment in ["<uuid:id>", "v-<uuid:id>", "<uuid:id>.json"] {
        for tail in ["", "/edit"] {
            let pattern = format!("/users/{segment}{tail}");
            assert!(matches(&format!("/users/*{tail}"), &pattern));
            assert!(matches(&format!("/users/:param{tail}"), &pattern));
            assert!(!matches("/users/*/delete", &pattern));
        }
    }
    assert!(matches("/users/v-*/edit", "/users/v-<uuid:id>/edit"));
    assert!(matches("/users/:param.json", "/users/<uuid:id>.json"));
    assert!(!matches("/users/*.txt", "/users/<uuid:id>.json"));
}
