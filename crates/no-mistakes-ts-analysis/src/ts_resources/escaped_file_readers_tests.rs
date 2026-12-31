use super::*;

macro_rules! escaped {
    ($case:ident) => {
        #[test]
        fn $case() {
            let result = facts(include_str!(concat!(
                "../../../../fixtures/test-plan/resource-impact/reader-escapes/",
                stringify!($case),
                ".ts"
            )));
            assert!(result
                .calls
                .iter()
                .any(|call| call.path.value == "../known.txt"));
            assert_eq!(result.diagnostics.len(), 1);
            assert_eq!(
                result.diagnostics[0].kind,
                ResourceDiagnosticKind::DynamicPath
            );
            assert_eq!(result.diagnostics[0].line, 6);
        }
    };
}

escaped!(callback);
escaped!(alias);
escaped!(reassigned);
escaped!(object);
escaped!(array);
escaped!(returned);
escaped!(named_export);
escaped!(default_export);
escaped!(call);
escaped!(apply);
escaped!(parenthesized);
escaped!(recursive);
escaped!(arrow);
escaped!(expression);
escaped!(named_expression);

#[test]
fn shadowed_references_leave_direct_calls_precise() {
    let result = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/reader-escapes/shadowed.ts"
    ));
    assert!(result
        .calls
        .iter()
        .any(|call| call.path.value == "../known.txt"));
    assert!(result.diagnostics.is_empty());
}
