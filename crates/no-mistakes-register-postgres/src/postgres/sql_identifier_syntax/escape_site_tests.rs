use super::tests::collect;
use super::*;

fn fixture() -> std::path::PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-no-offset")
        .join("opaque-escape-sites")
}

#[test]
fn opaque_escapes_retain_distinct_reference_spans_on_coinciding_lines() {
    let root = fixture();
    let path = root.join("src/query.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let invocation = source.find("helper( // TWO:").unwrap();
    let reference_span = |name: &str| {
        let needle = format!("\n    {name},");
        let start = invocation + source[invocation..].find(&needle).unwrap() + 5;
        (start as u32, (start + name.len()) as u32)
    };
    let expected_spans = [reference_span("query"), reference_span("options")]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();

    no_mistakes_core::ast::with_program(&path, &source, |program, _| {
        use no_mistakes_core::codebase::ts_source::facts::{
            collect_file_facts_from_program, TsFactContext, TsFactPlan,
        };
        let ts = collect_file_facts_from_program(
            &path,
            TsFactPlan {
                module_bindings: true,
                ..Default::default()
            },
            &TsFactContext::default(),
            &source,
            program,
            None,
            None,
        );
        let profile = EmbeddedSqlOptions::configured("@example/db", &[])
            .with_scoped_executors(&[], &["QueryExecutor".into(), "QueryOptions".into()]);
        let facts = collect(program, &ts, &source, &[profile]);
        let call_line = source
            .lines()
            .position(|line| line.contains("// TWO:"))
            .unwrap() as u32
            + 1;
        let unknown = facts.profiles[0]
            .1
            .iter()
            .filter(|call| call.line == call_line && matches!(call.input, Input::Unknown))
            .collect::<Vec<_>>();
        assert_eq!(unknown.len(), 2);
        assert_eq!(
            unknown
                .iter()
                .map(|call| call.span)
                .collect::<std::collections::BTreeSet<_>>(),
            expected_spans
        );
        assert_ne!(unknown[0].span, unknown[1].span);
        assert!(unknown
            .iter()
            .all(|call| call.span.0 > source.find("helper( // TWO:").unwrap() as u32));
    })
    .unwrap();
}
