#[test]
fn earlier_patterns_mask_only_possible_matches() {
    let source = include_str!("../../../../test-cases/playwright/larch-controls/precedence.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| {
            super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
        },
    )
    .unwrap();
    assert_eq!(mappings.entries.len(), 2, "{mappings:?}");
    assert_eq!(
        mappings.entries["/fern/ash"],
        ("/trees/1".to_owned(), super::mappings::Phase::Redirect)
    );
    assert_eq!(
        mappings.entries["/ridge"],
        ("/trees/3".to_owned(), super::mappings::Phase::Redirect)
    );
}

#[test]
fn next_config_unproven_destinations_do_not_supply_edges() {
    for (name, source) in [
        (
            "variable",
            include_str!("../../../../test-cases/playwright/larch-controls/variable.ts"),
        ),
        (
            "unknown-group",
            include_str!("../../../../test-cases/playwright/larch-controls/unknown-group.ts"),
        ),
        (
            "dynamic-group",
            include_str!("../../../../test-cases/playwright/larch-controls/dynamic-group.ts"),
        ),
        (
            "duplicate",
            include_str!("../../../../test-cases/playwright/larch-controls/duplicate.ts"),
        ),
        (
            "other-export",
            include_str!("../../../../test-cases/playwright/larch-controls/other-export.ts"),
        ),
        (
            "computed",
            include_str!("../../../../test-cases/playwright/larch-controls/computed.ts"),
        ),
        (
            "dynamic-method",
            include_str!("../../../../test-cases/playwright/larch-controls/dynamic-method.ts"),
        ),
        (
            "imported",
            include_str!("../../../../test-cases/playwright/larch-controls/imported.ts"),
        ),
        (
            "wrapped",
            include_str!("../../../../test-cases/playwright/larch-controls/wrapped.ts"),
        ),
        (
            "modified",
            include_str!("../../../../test-cases/playwright/larch-controls/modified.ts"),
        ),
        (
            "export",
            include_str!("../../../../test-cases/playwright/larch-controls/export.ts"),
        ),
        (
            "condition",
            include_str!("../../../../test-cases/playwright/larch-controls/condition.ts"),
        ),
        (
            "spread",
            include_str!("../../../../test-cases/playwright/larch-controls/spread.ts"),
        ),
    ] {
        let mappings = no_mistakes_ts_facts::ast::with_program(
            std::path::Path::new("next.config.ts"),
            source,
            |program, _| {
                super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
            },
        )
        .unwrap();
        assert!(mappings.incomplete);
        assert!(mappings.entries.is_empty(), "{name}");
    }
}

#[test]
fn standalone_and_headers_each_preserve_both_methods() {
    use super::mappings::Phase;
    for source in [
        include_str!("../../../../test-cases/playwright/larch-controls/standalone.ts"),
        include_str!("../../../../test-cases/playwright/larch-controls/headers.ts"),
    ] {
        let mappings = no_mistakes_ts_facts::ast::with_program(
            std::path::Path::new("next.config.ts"),
            source,
            |program, _| {
                super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
            },
        )
        .unwrap();
        assert!(!mappings.incomplete);
        assert_eq!(mappings.entries["/old"].1, Phase::Redirect);
        assert_eq!(mappings.entries["/alias"].1, Phase::After);
    }
}

#[test]
fn mounted_literal_uses_browser_source_and_app_destination() {
    let source = include_str!("../../../../test-cases/playwright/larch-controls/base-path.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| {
            super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
        },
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
    let source = include_str!("../../../../test-cases/playwright/quince-market/next.config.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| {
            super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
        },
    )
    .unwrap();
    assert!(mappings.possible_capture(None));
    assert!(mappings.possible_capture(Some("/market/old/${id}")));
    assert!(!mappings.possible_capture(Some("/elsewhere/${id}")));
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
    let source = include_str!("../../../../test-cases/playwright/larch-controls/capture-limits.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| {
            super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
        },
    )
    .unwrap();
    for path in [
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
    let source = include_str!("../../../../test-cases/playwright/larch-controls/capture-limits.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| {
            super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
        },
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
    let source = include_str!("../../../../test-cases/playwright/larch-controls/mounted-chain.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| {
            super::mappings::collect(std::path::Path::new("next.config.ts"), Some(program))
        },
    )
    .unwrap();
    assert!(mappings.shadows_page("/"));
    for path in ["/market/gate", "/market/aisle/42"] {
        assert_eq!(mappings.resolve(path).unwrap().1, None, "{path}");
    }
}
