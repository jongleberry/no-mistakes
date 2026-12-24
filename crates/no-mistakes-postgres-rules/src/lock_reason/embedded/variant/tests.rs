use super::*;
use crate::lock_reason::findings::SiteIdentity;
use crate::lock_reason::Policy;
use no_mistakes_postgres_engine::{
    extract_sql_statement_facts, statements::SqlFactSite, EmbeddedSqlSourcePosition, SqlByteOrigins,
};
use no_mistakes_postgres_sql::statement_facts::{SqlFactPosition, SqlVariantLocations};
use std::path::PathBuf;

const SQL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-lock-reason/fixture/source-map-fallbacks/helper.sql"
));

#[test]
fn lock_helpers_keep_variant_offsets_when_legacy_embedded_offsets_are_sparse() {
    #[derive(serde::Deserialize)]
    struct Input {
        helpers: std::collections::BTreeSet<String>,
    }
    let input: Input = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-reason/fixture/source-map-fallbacks/options.yml"
    )))
    .unwrap();
    let options = Policy {
        marker: crate::lock_reason::comment::DEFAULT_MARKER,
        helpers: &no_mistakes_postgres_engine::lock_inventory::LockHelperNames::new(input.helpers),
    };
    let mut statement = extract_sql_statement_facts(SQL);
    statement.origin_line = 1;
    let function_column = statement.function_calls[0].column;
    let start = 100u32;
    let offsets: SqlByteOrigins = (start..start + SQL.len() as u32).collect::<Vec<_>>().into();
    let helper_offset = Some(start as usize + SQL.find("lock_row").unwrap());
    let variant = EmbeddedSqlVariant {
        sql_source_offsets: offsets,
        ..Default::default()
    };
    let comments = CommentIndex::for_sql(SQL);
    let check = VariantContext {
        rel: "caller.ts",
        call_line: 7,
        helper_application: false,
        call_start: 6,
        marker: options.marker,
        sql_comments: &comments,
        variant: Some(&variant),
        syntax: None,
        ts_index: None,
        call_status: ReasonStatus::Absent,
        isolation: None,
    };
    for (mapped, reported, expected_offset) in [
        (Some("helper.ts"), Some("helper.ts"), helper_offset),
        (Some("other.ts"), Some("helper.ts"), None),
        (Some("helper.ts"), None, helper_offset),
        (None, None, helper_offset),
    ] {
        let call = EmbeddedSqlCall {
            line: 7,
            sql_text: Some(SQL.to_owned()),
            sql_source_positions: vec![EmbeddedSqlSourcePosition {
                sql_line: 1,
                sql_column: 1,
                source_line: 20,
                source_path: mapped.map(PathBuf::from),
                inserted: false,
            }],
            ..Default::default()
        };
        statement.variant_locations = reported.map(|reported| {
            let mut locations = SqlVariantLocations::default();
            locations.positions.insert(
                SqlFactSite::Function(0),
                SqlFactPosition {
                    sql_line: 1,
                    sql_column: function_column,
                    source_line: 20,
                    source_offset: None,
                    source_path: Some(reported.into()),
                    inserted_row: 0,
                },
            );
            locations
        });
        let positions = Positions::new(&call, 0);
        let mut out = FileOutcome::default();
        helper::check_embedded_helpers(&options, &check, &statement, &positions, &mut out);
        let [(actual, finding)] = out.unmarked.as_slice() else {
            panic!("expected one helper finding");
        };
        let resolved_path = reported.or(mapped);
        assert_eq!(finding.line, resolved_path.map_or(20, |_| 7));
        assert!(
            *actual
                == SiteIdentity::mapped(
                    resolved_path.map(PathBuf::from),
                    20,
                    function_column,
                    expected_offset,
                    check.call_start,
                ),
            "mapped {mapped:?}, reported {reported:?}"
        );
    }
    let call = EmbeddedSqlCall {
        sql_text: Some(SQL.to_owned()),
        ..Default::default()
    };
    let positions = Positions::new(&call, 0);
    assert_eq!(check.variant_offset(&positions, 1, 0), None);
    assert_eq!(check.variant_offset(&positions, 0, 1), None);
    assert_eq!(check.variant_offset(&positions, 2, 1), None);
}
