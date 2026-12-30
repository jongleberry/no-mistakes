use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_standard(source: &str) -> Vec<Location> {
    let path = Path::new("x.test.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let demand = SourceDemand {
        standard_tests: true,
        ..Default::default()
    };
    super::collect(demand, source, &parsed.program, &built.semantic)
}

#[test]
fn bun_registration_forms_inherit_and_overrides_stay_quiet() {
    for (name, source, inherited) in [
        (
            "each",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/each.test.ts"),
            2,
        ),
        (
            "if",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/if.test.ts"),
            2,
        ),
        (
            "skipIf",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/skip-if.test.ts"),
            2,
        ),
        (
            "todoIf",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/todo-if.test.ts"),
            2,
        ),
        (
            "serial",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/serial.test.ts"),
            2,
        ),
        (
            "concurrent",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/concurrent.test.ts"),
            2,
        ),
        (
            "only",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/only.test.ts"),
            2,
        ),
        (
            "failing",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/failing.test.ts"),
            2,
        ),
        (
            "chains",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/chain.test.ts"),
            2,
        ),
        (
            "timeouts",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/timeouts.test.ts"),
            8,
        ),
        (
            "skip and todo",
            include_str!("../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/forms/skip-todo.test.ts"),
            0,
        ),
    ] {
        let locations = collect_standard(source);
        let found = locations
            .iter()
            .filter(|location| matches!(location.shape, Shape::BunDefault))
            .count();
        assert_eq!(found, inherited, "{name}");
        assert!(
            !locations
                .iter()
                .any(|location| matches!(location.shape, Shape::BunDefaultUncertain)),
            "{name}"
        );
    }
}

#[test]
fn bun_options_follow_consts_and_mark_unreadable_overrides() {
    let source = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/dynamic/x.test.ts"
    );
    let locations = collect_standard(source);
    let inherited = locations
        .iter()
        .filter(|location| matches!(location.shape, Shape::BunDefault))
        .count();
    let uncertain = locations
        .iter()
        .filter(|location| matches!(location.shape, Shape::BunDefaultUncertain))
        .count();
    assert!(
        locations
            .iter()
            .all(|location| location.playwright_import.is_none()),
        "makeOptions() must not become a pending registration"
    );
    assert_eq!(inherited, 0);
    assert_eq!(uncertain, 8);
}

#[test]
fn bun_readable_const_objects_inherit() {
    let source = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/bun/packages/readable/x.test.ts"
    );
    let locations = collect_standard(source);
    let inherited = locations
        .iter()
        .filter(|location| matches!(location.shape, Shape::BunDefault))
        .count();
    assert_eq!(inherited, 2);
}
