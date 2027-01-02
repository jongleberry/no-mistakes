use super::*;

#[test]
fn exact_match() {
    assert!(matches("/api/v1/users", "/api/v1/users"));
}

#[test]
fn param_match() {
    assert!(matches("/api/v1/users/42", "/api/v1/users/:id"));
}

#[test]
fn wildcard_match() {
    assert!(matches("/api/v1/anything", "/api/v1/*"));
}

#[test]
fn catch_all_and_optional_catch_all_match_remaining_segments() {
    assert!(matches("/docs/a/b", "/docs/*"));
    assert!(matches("/shop", "/shop/**"));
    assert!(matches("/shop/a/b", "/shop/**"));
}

#[test]
fn length_mismatch() {
    assert!(!matches("/api/v1", "/api/v1/users"));
}

#[test]
fn dynamic_segments_reject_empty_segments() {
    assert!(!matches("/users//settings", "/users/:id/settings"));
}

#[test]
fn literal_mismatch() {
    assert!(!matches("/api/v1/users", "/api/v1/posts"));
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
fn interpolation_matches_dynamic_segment() {
    // `/user/${targetUsername}` navigates to the `[idOrUsername]` dynamic route.
    assert!(matches("/user/${targetUsername}", "/user/:idOrUsername"));
    assert!(matches(
        "/users/${id}/posts/${postId}",
        "/users/:id/posts/:postId"
    ));
}

#[test]
fn interpolation_matches_wildcard_tail_segments() {
    assert!(matches("/docs/${slug}", "/docs/*"));
    assert!(matches("/shop/${a}/${b}", "/shop/**"));
}

#[test]
fn interpolation_does_not_match_concrete_literal() {
    // An unresolved value is not assumed to equal a specific literal segment, so a
    // sibling literal route is not selected by an interpolated navigation.
    assert!(!matches("/user/${tab}", "/user/settings"));
}

#[test]
fn an_unknown_part_can_match_more_routes_than_it_links() {
    let can_match = |reference, pattern| {
        can_match_segments(&reference_segments(reference), &pattern_segments(pattern))
    };
    for (reference, pattern) in [
        ("/user/${}", "/user/settings"),
        ("/user/${}", "/user/:id"),
        ("/user/${}", "/user/settings/**"),
        ("/user/${}/edit", "/user/me/edit"),
        ("/user/1/${}", "/user/:id/posts"),
        ("/docs/${}", "/docs/*"),
        ("/${}", "/about"),
        // An unknown part next to text can hold a slash or a query.
        ("/en${}", "/en"),
        ("/en${}", "/en/about/team"),
        ("/en${}", "/:locale/about"),
        ("/${}-${}", "/a-b"),
        ("/settings${}/edit", "/settings/billing"),
    ] {
        assert!(can_match(reference, pattern), "{reference} {pattern}");
    }
    for (reference, pattern) in [
        ("/user/${}", "/user"),
        ("/user/${}", "/team/settings"),
        ("/user/${}", "/user/settings/billing"),
        ("/user/${}/edit", "/user/me"),
        ("/en${}", "/fr"),
        ("/en/a${}", "/en"),
    ] {
        assert!(!can_match(reference, pattern), "{reference} {pattern}");
    }
}

#[test]
fn sveltekit_optional_rest_inline_and_escaped_matching_and_specificity() {
    assert!(matches("/about", "/:lang?/about"));
    assert!(matches("/en/about", "/:lang?/about"));
    assert!(!matches("/en/fr/about", "/:lang?/about"));
    assert!(matches("/files/edit", "/files/**/edit"));
    assert!(matches("/files/a/b/edit", "/files/**/edit"));
    assert!(!matches("/files/a/b/view", "/files/**/edit"));
    assert!(matches("/archive-2026", "/archive-[year]"));
    assert!(!matches("/archive-", "/archive-[year]"));
    assert!(matches("/a%2fb", "/a%2Fb"));

    let spec = |ref_url, pat| {
        match_specificity(&reference_segments(ref_url), &pattern_segments(pat)).unwrap()
    };
    assert!(spec("/about", "/about") > spec("/about", "/:lang?/about"));
    assert!(spec("/about", "/:lang?/about") > spec("/about", "/:slug"));
    assert!(spec("/shop", "/shop") > spec("/shop", "/shop/**"));
    assert!(spec("/users/new", "/users/new") > spec("/users/new", "/users/:id"));
    assert!(spec("/users/1", "/users/:id") > spec("/users/1", "/users/*"));
    assert!(spec("/users/1", "/users/*") > spec("/users/1", "/users/**"));
    assert!(spec("/files/a/b/edit", "/files/**/edit") > spec("/files/a/b/edit", "/files/**"));
    assert!(spec("/archive-2026", "/archive-[year]") > spec("/archive-2026", "/:slug"));
    assert_eq!(
        spec("/items/99", "/items/:id"),
        spec("/items/99", "/items/:slug")
    );

    let can_match = |reference, pattern| {
        can_match_segments(&reference_segments(reference), &pattern_segments(pattern))
    };
    assert!(can_match("/${}/about", "/:lang?/about"));
    assert!(can_match("/about", "/:lang?/about"));
    assert!(!can_match("/en/fr/about", "/:lang?/about"));
    assert!(can_match("/files/${}/edit", "/files/**/edit"));
    assert!(can_match("/files/edit", "/files/**/edit"));
    assert!(!can_match("/files/a/view", "/files/**/edit"));
    assert!(can_match("/archive-${}", "/archive-[year]"));
    assert!(can_match("/archive-2026", "/archive-[year]"));
    assert!(!can_match("/other-2026", "/archive-[year]"));
    assert!(!matches("/other-${id}", "/archive-[year]"));
    assert!(!can_match("/other-${id}", "/archive-[year]"));
    assert!(!matches("/${id}", "/archive-[year]"));
    assert!(can_match("/${id}", "/archive-[year]"));
    assert!(matches("/archive-${year}", "/archive-[year]"));
    assert!(!matches("/pre-${a}-other", "/pre-[id]-post"));
    assert!(!can_match("/pre-${a}-other", "/pre-[id]-post"));
    assert!(matches("/pre-${a}-post", "/pre-[id]-post"));
    assert!(!matches("/archive-${a-b}", "/archive-[x]-[y]"));
    assert!(matches("/pre-foo-post", "/pre-[[opt]]-post"));
    assert!(matches("/pre--post", "/pre-[[opt]]-post"));
    assert!(matches("/pre-a-b-post", "/pre-[...rest]-post"));
    assert!(matches("/pre--post", "/pre-[...rest]-post"));
    assert!(has_inline_param("archive-[year]"));
    assert!(!has_inline_param(":id"));
}
