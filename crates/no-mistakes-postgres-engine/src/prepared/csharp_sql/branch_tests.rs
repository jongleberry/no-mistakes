use super::extract;

#[test]
fn choices_preserve_known_and_dynamic_sql_at_the_same_execution() {
    let calls = extract(include_str!(
        "../../../../../test-cases/rules/postgres-no-offset/fixture/native-branches/src/Choices.cs"
    ))
    .unwrap();
    let mut executions = std::collections::BTreeMap::new();
    for call in &calls {
        executions
            .entry(call.line)
            .or_insert_with(Vec::new)
            .push(call.sql_text.as_deref());
    }
    assert_eq!(executions.len(), 14);
    for (index, alternatives) in executions.values().enumerate() {
        assert_eq!(
            alternatives.contains(&Some("SELECT 1 OFFSET 1")),
            index % 2 == 0,
            "execution {index}"
        );
        assert_eq!(
            alternatives.contains(&None),
            index == 8,
            "execution {index}"
        );
    }
}

#[test]
fn unresolved_command_text() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Branch.cs"
    ))
    .unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(
        texts,
        [
            Some("SELECT 1"),
            Some("SELECT 2"),
            None,
            Some("SELECT 5"),
            None
        ]
    );
}

#[test]
fn only_reachable_text_reaches_the_reader() {
    let calls = extract(include_str!(
        "../../../../../test-cases/rules/postgres-no-offset/fixture/native-branches/src/Exits.cs"
    ))
    .unwrap();
    let mut sites = std::collections::BTreeMap::new();
    for call in &calls {
        sites
            .entry(call.line)
            .or_insert_with(Vec::new)
            .push(call.sql_text.as_deref());
    }
    assert_eq!(sites.len(), 26);
    for (index, (line, texts)) in sites.iter().enumerate() {
        assert_eq!(texts.contains(&None), index == 24, "line {line}: {texts:?}");
        assert!(!texts.contains(&Some("SELECT 3 OFFSET 2")), "line {line}");
        assert_eq!(
            texts.iter().flatten().any(|sql| sql.contains("OFFSET")),
            index < 24 && index % 2 == 0,
            "line {line}: {texts:?}"
        );
    }
}
