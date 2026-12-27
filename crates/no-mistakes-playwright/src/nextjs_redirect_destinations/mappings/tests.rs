#[test]
fn mounted_literal_uses_browser_source_and_app_destination() {
    let source = include_str!("../../../../../test-cases/playwright/larch-controls/base-path.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    assert!(!mappings.incomplete);
    assert_eq!(
        mappings.resolve("/garden/grove").unwrap().1.as_deref(),
        Some("/trees/42")
    );
    assert_eq!(mappings.resolve("/grove"), None);
}

#[test]
fn mounted_captures_preserve_values_and_cardinality() {
    let source = include_str!("../../../../../test-cases/playwright/quince-market/next.config.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    assert!(mappings.possible_source(None));
    assert!(mappings.possible_source(Some("/market/old/${id}")));
    assert!(!mappings.possible_source(Some("/elsewhere/${id}")));
    for (path, target) in [
        ("/market/stall", "/fruit/42"),
        ("/market/OLD/Pear", "/fruit/Pear"),
        ("/outside/9", "/fruit/9"),
        ("/market/trail", "/fruit"),
        ("/market/trail/a/b", "/fruit/a/b"),
        ("/market/crate/a/b", "/fruit/a/b"),
        ("/market/lot/123", "/fruit/123"),
        ("/market/basket", "/fruit/12"),
        ("/market/basket/pear", "/fruit/12"),
    ] {
        assert_eq!(
            mappings.resolve(path).unwrap().1.as_deref(),
            Some(target),
            "{path}"
        );
    }
    for path in [
        "/stall",
        "/market/crate",
        "/market/lot/pear",
        "/market/outside/9",
        "/market/remote",
    ] {
        assert_eq!(mappings.resolve(path), None, "{path}");
    }
    for path in [
        "/remote",
        "/export",
        "/market/seed/elm",
        "/market/old/${id}",
    ] {
        assert_eq!(mappings.resolve(path).unwrap().1, None, "{path}");
    }
}

#[test]
fn missing_duplicate_and_chained_captures_cannot_prove_a_page() {
    let source =
        include_str!("../../../../../test-cases/playwright/larch-controls/capture-limits.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    for path in [
        "/grove/old/lime",
        "/grove/pair/a/b",
        "/grove/tree/a/b",
        "/grove/berry",
        "/grove/orchard/vendor",
    ] {
        assert_eq!(mappings.resolve(path).unwrap().1, None, "{path}");
    }
    for path in ["/welcome", "/grove/sprout/pear"] {
        assert_eq!(
            mappings.resolve(path).unwrap().1.as_deref(),
            Some("/"),
            "{path}"
        );
    }
    assert_eq!(
        mappings
            .resolve("/grove/orchard/lime")
            .unwrap()
            .1
            .as_deref(),
        Some("/fruit/lime")
    );
}

#[test]
fn redirect_coverage_respects_required_and_optional_tail_lengths() {
    let source =
        include_str!("../../../../../test-cases/playwright/larch-controls/capture-limits.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    for page in ["/many/*", "/any/**", "/one", "/one/:slug"] {
        assert!(mappings.shadows_page(page), "{page}");
    }
    for page in ["/many/**", "/many", "/one/*", "/one/a/b", "/sprout"] {
        assert!(!mappings.shadows_page(page), "{page}");
    }
}

#[test]
fn a_mounted_root_can_continue_a_literal_or_captured_chain() {
    let source =
        include_str!("../../../../../test-cases/playwright/larch-controls/mounted-chain.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    assert!(mappings.shadows_page("/"));
    assert_eq!(
        mappings.resolve("/market/gate").unwrap().1.as_deref(),
        Some("/fruit/42")
    );
    assert_eq!(mappings.resolve("/market/aisle/42").unwrap().1, None);
}

#[test]
fn a_required_id_cannot_shadow_the_mounted_root() {
    let source = include_str!("../../../../../test-cases/playwright/larch-controls/required-id.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    assert!(!mappings.shadows_page("/"));
    assert!(mappings.shadows_page("/:slug"));
}

#[test]
fn incoming_rewrites_can_serve_a_redirected_page() {
    let source = include_str!("../../../../../test-cases/playwright/larch-controls/incoming.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::collect(std::path::Path::new("next.config.ts"), Some(program)),
    )
    .unwrap();
    for path in [
        "/users/jane.doe",
        "/users/${id}",
        "/en/other/about",
        "/photo/42",
        "/de/about",
    ] {
        assert_eq!(mappings.resolve(path), None, "{path}");
    }
    assert_eq!(
        mappings.resolve("/en/about"),
        Some((super::Phase::Redirect, None))
    );
    assert_eq!(
        mappings.resolve("/open").unwrap().1.as_deref(),
        Some("/fruit/12")
    );
    assert!(!mappings.shadows_page_with("/choice", |_, path| path == "/fruit/45"));
    assert!(mappings.shadows_page("/blocked"));
    assert!(!mappings.shadows_page("/restored"));
    assert!(!mappings.shadows_page("/draft"));
    assert_eq!(mappings.resolve("/preview"), None);
    assert!(!mappings.shadows_page("/old/:id"));
    assert!(mappings.shadows_page("/archive/:id"));
    assert!(mappings.shadows_page("/bridge/:id"));
    assert!(!mappings.shadows_page("/hidden/:id"));
    assert!(mappings.shadows_page("/alias/:id"));
    assert!(!mappings.shadows_page("/alias/*"));
    assert_eq!(
        mappings.resolve("/alias/42").unwrap().1.as_deref(),
        Some("/old/42")
    );
}

#[test]
fn only_identity_wrappers_can_prove_a_destination() {
    let path = std::path::Path::new("next.config.ts");
    for source in [
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/arguments.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/async.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/destructure.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/different.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/factory.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/member.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/parameters.ts"),
        include_str!("../../../../../test-cases/playwright/larch-controls/wrappers/transform.ts"),
    ] {
        let mappings = no_mistakes_ts_facts::ast::with_program(path, source, |program, _| {
            super::collect(path, Some(program))
        })
        .unwrap();
        assert!(mappings.incomplete, "{source}");
        assert!(!mappings.has_rules(), "{source}");
        assert_eq!(mappings.resolve("/old"), None, "{source}");
    }
}
