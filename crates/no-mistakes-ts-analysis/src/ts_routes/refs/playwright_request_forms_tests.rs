use super::*;

#[test]
fn classifies_every_playwright_request_form_without_silent_drops() {
    let source = super::tests::route_fixture_source("playwright-request-forms.ts");
    let facts = extract_route_ref_facts(&source, "playwright-request-forms.ts");

    let route_lines: Vec<_> = facts
        .route_refs
        .iter()
        .map(|r| (r.line, r.method.as_deref(), r.pattern.as_str()))
        .collect();
    assert_eq!(
        route_lines,
        vec![
            (4, Some("GET"), "/api/items/1"),
            (5, Some("POST"), "/api/items/1"),
            (6, Some("PUT"), "/api/items/1"),
            (7, Some("PATCH"), "/api/items/1"),
            (8, Some("DELETE"), "/api/items/1"),
            (9, Some("HEAD"), "/api/items/1"),
            (10, Some("POST"), "/api/items/1"),
            (12, Some("GET"), "/api/items/1"),
        ]
    );

    let pw_lines: Vec<_> = facts
        .playwright
        .requests
        .iter()
        .map(|r| (r.line, r.method.as_deref(), &r.target, &r.origin))
        .collect();
    assert_eq!(
        pw_lines,
        vec![
            (
                11,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                13,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                14,
                Some("GET"),
                &PlaywrightRequestTarget::BaseUrlPrefixed("/api/items/1".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                15,
                Some("GET"),
                &PlaywrightRequestTarget::BaseUrlPrefixed("/".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                16,
                Some("GET"),
                &PlaywrightRequestTarget::BaseUrlPrefixed("/api/items/1".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                17,
                Some("GET"),
                &PlaywrightRequestTarget::Relative("api/items/1".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                18,
                Some("GET"),
                &PlaywrightRequestTarget::Relative("api/items/:param".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                19,
                Some("GET"),
                &PlaywrightRequestTarget::AbsoluteUrl("http://localhost:3000/api/items/1".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                20,
                Some("GET"),
                &PlaywrightRequestTarget::AbsoluteUrl(
                    "https://other.example.com/api/items/1".into()
                ),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                21,
                Some("GET"),
                &PlaywrightRequestTarget::AbsoluteUrl("//localhost:3000/api/items/1".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                22,
                Some("GET"),
                &PlaywrightRequestTarget::AbsoluteUrl("//other.example.com/api/items/1".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                23,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                25,
                None,
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                26,
                None,
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                27,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                28,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                29,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                33,
                Some("GET"),
                &PlaywrightRequestTarget::Unreadable,
                &PlaywrightTestOrigin::Playwright
            ),
            (
                35,
                Some("GET"),
                &PlaywrightRequestTarget::AbsoluteUrl("//localhost:3000/api/items/:param".into()),
                &PlaywrightTestOrigin::Playwright
            ),
            (
                36,
                Some("GET"),
                &PlaywrightRequestTarget::AbsoluteUrl(
                    "http://localhost:3000/api/items/:param".into()
                ),
                &PlaywrightTestOrigin::Playwright
            ),
        ]
    );
}

#[test]
fn resolves_context_options_in_property_order_and_keeps_explicit_urls() {
    use PlaywrightRequestTarget::{AbsoluteUrl, BaseUrlPrefixed, ContextUrl, Relative, Unreadable};
    let file = "playwright-context-options.ts";
    let source = super::tests::route_fixture_source(file);
    let facts = extract_route_ref_facts(&source, file);
    assert_eq!(
        facts
            .playwright
            .requests
            .into_iter()
            .map(|call| call.target)
            .collect::<Vec<_>>(),
        [
            Relative("items".into()),
            ContextUrl("https://app.example/v2/items".into()),
            ContextUrl("https://app.example/items".into()),
            AbsoluteUrl("https://other.example/items".into()),
            BaseUrlPrefixed("/items".into()),
            Unreadable,
            Unreadable,
            Unreadable,
            Unreadable,
            Relative("items".into()),
        ]
    );
}
