use super::text_parses_as_sql_statements;

const TABLE: &str = include_str!("../../../../fixtures/postgres/raw-sql-literal/label-table.tsv");

#[test]
fn label_table_matches_expected_results() {
    let wrong: Vec<String> = TABLE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let mut columns = line.split('\t');
            let (Some(kind), Some(form), Some(expected), Some(text)) = (
                columns.next(),
                columns.next(),
                columns.next(),
                columns.next(),
            ) else {
                panic!("malformed row: {line:?}");
            };
            let actual = if text_parses_as_sql_statements(text) {
                "report"
            } else {
                "quiet"
            };
            let parses = crate::parse::PreparedSql::new(text).parse().is_ok();
            (actual != expected)
                .then(|| format!("{kind} {form}: {text:?} is {actual} (parses: {parses})"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
