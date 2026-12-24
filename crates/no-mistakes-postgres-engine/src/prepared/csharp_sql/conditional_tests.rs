use super::extract;
use crate::EmbeddedSqlKind;

#[test]
fn nested_conditional_access_executors_stay_dynamic() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/ConditionalAccess.cs"
    ))
    .unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(
        calls
            .iter()
            .map(|call| (call.line, call.callee.as_str(), call.kind))
            .collect::<Vec<_>>(),
        [
            (5, "ExecuteReader", EmbeddedSqlKind::Dynamic),
            (6, "ExecuteReader", EmbeddedSqlKind::Dynamic),
            (7, "ExecuteReader", EmbeddedSqlKind::Dynamic),
        ]
    );
}
