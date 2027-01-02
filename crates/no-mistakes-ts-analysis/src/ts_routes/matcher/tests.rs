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

fn matches_segments(reference: &[&str], defined: &[&str]) -> bool {
    SegmentMatcher::default().matches(reference, defined)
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

#[test]
fn affixed_dynamic_segments_require_matching_prefixes_and_suffixes() {
    // Colon parameter with suffix / prefix / both
    assert!(matches("/api/docs/ann.md", "/api/docs/:name.md"));
    assert!(!matches("/api/docs/ann.txt", "/api/docs/:name.md"));
    assert!(!matches("/api/docs/.md", "/api/docs/:name.md"));
    assert!(matches("/api/docs/:param", "/api/docs/:name.md"));
    assert!(matches("/api/docs/:param.md", "/api/docs/:name.md"));
    assert!(!matches("/api/docs/:param.txt", "/api/docs/:name.md"));

    assert!(matches(
        "/api/prefixed/v-ann.md",
        "/api/prefixed/v-:name.md"
    ));
    assert!(!matches(
        "/api/prefixed/w-ann.md",
        "/api/prefixed/v-:name.md"
    ));
    assert!(!matches(
        "/api/prefixed/v-ann.txt",
        "/api/prefixed/v-:name.md"
    ));
    assert!(!matches("/api/prefixed/v-.md", "/api/prefixed/v-:name.md"));
    assert!(matches(
        "/api/prefixed/v-:param",
        "/api/prefixed/v-:name.md"
    ));
    assert!(!matches(
        "/api/prefixed/w-:param",
        "/api/prefixed/v-:name.md"
    ));
    assert!(matches(
        "/api/prefixed/:param.md",
        "/api/prefixed/v-:name.md"
    ));
    assert!(!matches(
        "/api/prefixed/:param.txt",
        "/api/prefixed/v-:name.md"
    ));
    assert!(matches("/api/docs/a-b", "/api/docs/:a-:b"));
    assert!(!matches("/api/docs/ab", "/api/docs/:a-:b"));

    // Braced and converter segments
    assert!(matches("/api/files/report.md", "/api/files/{name}.md"));
    assert!(!matches("/api/files/report.txt", "/api/files/{name}.md"));
    assert!(matches("/api/files/:param", "/api/files/{name}.md"));
    assert!(!matches("/api/files/:param.txt", "/api/files/{name}.md"));
    assert!(matches("/api/files/report.md", "/api/files/<str:name>.md"));
    assert!(!matches(
        "/api/files/report.txt",
        "/api/files/<str:name>.md"
    ));
    assert!(matches("/api/files/:param", "/api/files/<str:name>.md"));
    assert!(!matches(
        "/api/files/:param.txt",
        "/api/files/<str:name>.md"
    ));
    assert!(matches("/files/:param", "/files/<path:splat>.txt"));
    assert!(matches("/files/a/:param", "/files/<path:splat>.txt"));
    assert!(!matches("/files/:param.md", "/files/<path:splat>.txt"));
    assert!(!matches("/files/a/:param.md", "/files/<path:splat>.txt"));
    assert!(is_dynamic_definition_segment(":name.md"));
    assert!(is_dynamic_definition_segment("v-:name.md"));
    assert!(is_dynamic_definition_segment("{name}.md"));
    assert!(!is_dynamic_definition_segment("settings"));

    // Constrained converters reject impossible dynamic affixes
    assert!(matches("/items/v-1:param", "/items/v-<int:id>"));
    assert!(!matches("/items/v-a:param", "/items/v-<int:id>"));
    assert!(!matches("/items/w-:param", "/items/v-<int:id>"));

    assert!(!matches_for_test_plan(
        "/api/docs/ann.txt",
        "/api/docs/:name.md"
    ));
    assert!(!matches_for_test_plan(
        "/api/docs/:param.txt",
        "/api/docs/:name.md"
    ));
    assert!(matches_for_test_plan(
        "/api/docs/ann.md",
        "/api/docs/:name.md"
    ));
    assert!(matches_for_test_plan(
        "/api/prefixed/v-ann.md",
        "/api/prefixed/v-:name.md"
    ));
    assert!(!matches("/api/docs/ann.txt", "/api/docs/:name.md"));
}

#[test]
fn route_plan_fixed_affixes_preserve_possible_matches() {
    for path in [
        "/posts/x.md",
        "/posts/café.md",
        "/posts/x%2emd",
        "/posts/x%2Emd?y",
        "/posts/:param",
        "/posts/:param.md",
        "/posts/x.:param",
        "/posts/*",
    ] {
        assert!(matches_for_test_plan(path, "/posts/:id.md"), "{path}");
    }
    for path in [
        "/posts/x.json",
        "/posts/x",
        "/posts/x%2Ejson",
        "/posts/:param.json",
        "/posts/x.md.json",
    ] {
        assert!(!matches_for_test_plan(path, "/posts/:id.md"), "{path}");
        assert!(matches_for_test_plan(path, "/posts/:rest*"), "{path}");
    }
    assert!(matches_for_test_plan("/posts/x/y.json", "/posts/:rest*"));
    assert!(matches_for_test_plan("/posts/v-:param", "/posts/v-:id.md"));
    assert!(!matches_for_test_plan("/posts/a-:param", "/posts/v-:id.md"));
}

#[test]
fn match_certainty_marks_unknown_affixes_uncertain() {
    assert_eq!(
        match_certainty("/api/docs/ann.md", "/api/docs/:name.md"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/docs/ann.txt", "/api/docs/:name.md"),
        None
    );
    assert_eq!(
        match_certainty("/api/docs/:param", "/api/docs/:name"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/docs/:param", "/api/docs/:name.md"),
        Some(MatchCertainty::Uncertain)
    );
    assert_eq!(
        match_certainty("/api/docs/:param.md", "/api/docs/:name.md"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/docs/v-:param", "/api/docs/v-:name.md"),
        Some(MatchCertainty::Uncertain)
    );
    assert_eq!(
        match_certainty("/api/docs/v-:param.md", "/api/docs/v-:name.md"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/docs/:param", "/api/docs/v-:name.md"),
        Some(MatchCertainty::Uncertain)
    );
    assert_eq!(
        match_certainty("/api/docs/:param", "/api/:lang?/docs/:name.md"),
        Some(MatchCertainty::Uncertain)
    );
    assert_eq!(
        match_certainty("/api/docs/ann.md", "/api/:lang?/docs/:name.md"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/v1/docs/:param", "/api/**/docs/:name.md"),
        Some(MatchCertainty::Uncertain)
    );
    assert_eq!(
        match_certainty("/api/v1/docs/:param", "/api/**/docs/:name"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/users/:param", "/api/users/<id>"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/users/user-:param", "/api/users/user-<id>"),
        Some(MatchCertainty::Certain)
    );
    assert_eq!(
        match_certainty("/api/users/:param", "/api/users/user-<id>"),
        Some(MatchCertainty::Uncertain)
    );
    assert_eq!(
        match_certainty("/api/users/:param", "/api/users/<int:id>"),
        Some(MatchCertainty::Uncertain)
    );
}
