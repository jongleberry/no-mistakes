use super::{EmbeddedSqlCall, Positions};

const SQL: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test-cases/rules/postgres-lock-inventory/fixture/positions/unicode.sql"
));

#[test]
fn unicode_columns_distinguish_mapped_bytes_from_zero_origins() {
    let mut offsets = vec![0; SQL.len()];
    offsets[10] = 172;
    offsets[21] = 230;
    let call = EmbeddedSqlCall {
        line: 7,
        sql_text: Some(SQL.to_owned()),
        sql_source_offsets: offsets.into(),
        ..EmbeddedSqlCall::default()
    };
    let positions = Positions::new(&call, 0);

    assert_eq!(positions.source(1, 9), (None, 7, 9));
    assert_eq!(positions.mapped_offset(1, 10), Some(172));
    assert_eq!(positions.origin(2, 9), (None, 8, Some(230), 9));
    assert_eq!(positions.mapped_offset(0, 1), None);
    assert_eq!(positions.mapped_offset(1, 0), None);
    assert_eq!(positions.mapped_offset(4, 1), None);
}
