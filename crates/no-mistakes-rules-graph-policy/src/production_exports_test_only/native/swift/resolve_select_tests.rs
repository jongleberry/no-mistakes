use super::{accepts, fits};
use no_mistakes_core::codebase::swift::exports::calls::SwiftArg;
use no_mistakes_core::codebase::swift::exports::{SwiftCall, SwiftLiteral, SwiftParam};

fn param(label: Option<&str>, ty: &str) -> SwiftParam {
    SwiftParam {
        label: label.map(str::to_owned),
        ty: ty.to_owned(),
        has_default: false,
        variadic: false,
    }
}

fn call(args: &[(Option<&str>, Option<SwiftLiteral>)], trailing_closure: bool) -> SwiftCall {
    SwiftCall {
        module: None,
        name: "f".to_owned(),
        args: args
            .iter()
            .map(|(label, literal)| SwiftArg {
                label: label.map(str::to_owned),
                literal: *literal,
            })
            .collect(),
        trailing_closure,
    }
}

#[test]
fn literals_only_rule_out_standard_scalar_parameters() {
    assert!(fits(Some(SwiftLiteral::Int), "Double"));
    assert!(fits(Some(SwiftLiteral::Int), "Int?"));
    assert!(!fits(Some(SwiftLiteral::Int), "String"));
    assert!(!fits(Some(SwiftLiteral::Double), "Int"));
    assert!(!fits(Some(SwiftLiteral::Bool), "Double"));
    assert!(!fits(Some(SwiftLiteral::Str), "Bool"));
    assert!(fits(Some(SwiftLiteral::Str), "Substring"));
    assert!(fits(Some(SwiftLiteral::Str), "CustomLiteralType"));
    assert!(fits(None, "Int"));
}

#[test]
fn calls_select_by_label_count_defaults_variadics_and_closures() {
    let one = [param(None, "Int")];
    let int = (None, Some(SwiftLiteral::Int));
    assert!(accepts(&one, &call(&[int], false)));
    assert!(!accepts(&one, &call(&[], false)));
    assert!(!accepts(&one, &call(&[int, int], false)));
    assert!(!accepts(
        &one,
        &call(&[(Some("by"), Some(SwiftLiteral::Int))], false)
    ));
    assert!(accepts(&one, &call(&[], true)));

    let mut defaulted = [param(None, "Int"), param(Some("second"), "Int")];
    defaulted[1].has_default = true;
    assert!(accepts(&defaulted, &call(&[int], false)));
    assert!(accepts(
        &defaulted,
        &call(&[int, (Some("second"), None)], false)
    ));

    let mut variadic = [param(None, "Int")];
    variadic[0].variadic = true;
    assert!(accepts(&variadic, &call(&[int, int, int], false)));
    assert!(accepts(&variadic, &call(&[], false)));

    let mut labeled = [param(Some("values"), "Int")];
    labeled[0].variadic = true;
    let values = (Some("values"), Some(SwiftLiteral::Int));
    assert!(accepts(&labeled, &call(&[values, int, int], false)));
    assert!(!accepts(
        &labeled,
        &call(&[values, (None, Some(SwiftLiteral::Str))], false)
    ));
}
