#[test]
fn earlier_patterns_mask_only_possible_matches() {
    let source = include_str!("../../../../test-cases/playwright/larch-controls/precedence.ts");
    let mappings = no_mistakes_ts_facts::ast::with_program(
        std::path::Path::new("next.config.ts"),
        source,
        |program, _| super::mappings::collect(program),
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
            |program, _| super::mappings::collect(program),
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
            |program, _| super::mappings::collect(program),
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
        |program, _| super::mappings::collect(program),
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
        |program, _| super::mappings::collect(program),
    )
    .unwrap();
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
