use super::{BoundaryRules, CORE_FALLBACK};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::source_store_for_files;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::Path;

#[test]
fn core_fallback_boundary_hooks_are_safe_noops() {
    let table: &BoundaryRules = &CORE_FALLBACK;
    let root = Path::new(".");
    let rule = RuleDef::default();
    let config = NoMistakesConfig::default();
    let sources = source_store_for_files(&[]);
    let facts = CheckFactMap::default();

    (table.server_route_validate)(&rule).unwrap();
    let extracted = crate::ast::with_program(Path::new("a.ts"), "export const x = 1;", |p, s| {
        (table.server_route_extract_program)(Path::new("a.ts"), s, p, None)
    })
    .unwrap();
    assert_eq!(extracted, Default::default());
    assert!((table.server_route_configured_native_paths)(root, &config, &[], None).is_empty());
    assert_eq!(
        (table.server_route_extract_native)(Path::new("a.rs"), ""),
        (Default::default(), None)
    );
    assert!(!(table.server_route_uses_csharp_projects)(
        root,
        &config,
        &[]
    ));
    assert!((table.server_route_check)(root, &config)
        .unwrap()
        .is_empty());
    let sr = (table.server_route_diagnostics)(root, &config, &facts, &sources, None, false, None)
        .unwrap();
    assert!(sr.findings.is_empty() && sr.advisories.is_empty());

    (table.workspace_cycles_validate)(&rule).unwrap();
    assert!((table.workspace_cycles_check)(root, &config, &[], &sources)
        .unwrap()
        .is_empty());

    (table.tsconfig_alias_validate)(&rule).unwrap();
    assert!((table.tsconfig_alias_check)(root, &config)
        .unwrap()
        .is_empty());
    let alias = (table.tsconfig_alias_diagnostics)(root, &config, &[], &sources, false).unwrap();
    assert!(alias.findings.is_empty() && alias.advisories.is_empty());

    (table.tsconfig_coverage_validate)(&rule).unwrap();
    assert!(
        (table.tsconfig_coverage_check)(root, &config, &[], &sources)
            .unwrap()
            .is_empty()
    );
}
