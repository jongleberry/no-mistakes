use std::path::PathBuf;

#[test]
fn invalid_utf8_caller_directive_still_matches() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-conflict-ordering/invalid-utf8");
    let path = root.join("caller.ts");
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let dedup = super::super::VariantFindingDedup::for_root(&root, &sources);
    let facts = crate::codebase::postgres::SqlStatementFileFacts {
        path,
        variant_locations: Some(crate::codebase::postgres::statements::SqlVariantLocations {
            original_call_line: 2,
            ..Default::default()
        }),
        ..Default::default()
    };
    let locations = facts.variant_locations.clone().unwrap();
    let hit = dedup.caller_suppression(&facts, &locations, "postgres-conflict-ordering");
    assert_eq!(hit, Some(("caller.ts".to_string(), 2)));
}

#[test]
fn attributed_advice_source_handles_missing_and_helper_sources() {
    use crate::codebase::postgres::statements::{
        SqlFactPosition, SqlFactSite, SqlVariantLocations,
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-advice");
    let execution = root.join("src/execution.ts");
    let helper = root.join("src/helper.ts");
    let suppressed = root.join("src/suppressed-execution.ts");
    let sources = crate::codebase::rules::source_store_for_files(&[
        execution.clone(),
        helper.clone(),
        suppressed.clone(),
    ]);
    let empty = super::super::VariantFindingDedup::default();
    let site = SqlFactSite::ViewUse(0);
    let facts = crate::codebase::postgres::SqlStatementFileFacts {
        path: execution.clone(),
        ..Default::default()
    };
    assert!(empty
        .attributed_advice_source(&facts, site.clone(), "r")
        .is_none());

    let dedup = super::super::VariantFindingDedup::for_root(&root, &sources);
    let mut with_loc = facts.clone();
    with_loc.variant_locations = Some(SqlVariantLocations {
        original_call_line: 4,
        positions: vec![(
            site.clone(),
            SqlFactPosition {
                sql_line: 3,
                sql_column: 5,
                source_path: Some(helper.clone()),
                inserted_line: None,
                source_line: 3,
                source_offset: None,
            },
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    });
    let resolved = dedup.attributed_advice_source(
        &with_loc,
        site.clone(),
        "postgres-no-duplicate-keyed-lookups",
    );
    assert_eq!(
        resolved
            .as_ref()
            .map(|(file, line, _)| (file.as_str(), *line)),
        Some(("src/helper.ts", 3))
    );

    with_loc.path = suppressed;
    with_loc
        .variant_locations
        .as_mut()
        .unwrap()
        .original_call_line = 5;
    let suppressed_hit = dedup.attributed_advice_source(
        &with_loc,
        site.clone(),
        "postgres-no-duplicate-keyed-lookups",
    );
    assert_eq!(
        suppressed_hit
            .as_ref()
            .map(|(file, line, _)| (file.as_str(), *line)),
        Some(("src/suppressed-execution.ts", 5))
    );

    let locations = with_loc.variant_locations.as_ref().unwrap();
    let position = locations.position(site.clone()).unwrap();
    assert!(empty
        .attributed_advice_source(&with_loc, site.clone(), "r")
        .is_none());
    assert!(empty.foreign_file(&with_loc, position).is_none());
    assert!(empty
        .caller_suppression(&with_loc, locations, "r")
        .is_none());
    assert!(dedup
        .attributed_advice_source(&with_loc, SqlFactSite::ViewUse(99), "r")
        .is_none());

    let mut missing_caller = with_loc.clone();
    missing_caller.path = root.join("src/missing.ts");
    assert!(dedup
        .caller_suppression(&missing_caller, locations, "r")
        .is_none());

    let mut missing_helper = facts;
    missing_helper.variant_locations = Some(SqlVariantLocations {
        original_call_line: 4,
        positions: vec![(
            site.clone(),
            SqlFactPosition {
                sql_line: 3,
                sql_column: 5,
                source_path: Some(root.join("src/missing-helper.ts")),
                inserted_line: None,
                source_line: 3,
                source_offset: None,
            },
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    });
    assert!(dedup
        .attributed_advice_source(&missing_helper, site, "r")
        .is_none());
}
