use super::call_arguments;
use crate::queue_rate_limit_error_delay::host::RateLimitFileFacts;
use no_mistakes_ts_facts::module_facts::{ModuleDiagnostic, TypeScriptModuleFacts};

#[test]
fn call_arguments_handles_parse_errors_missing_module_and_unsafe_diagnostics() {
    let broken = RateLimitFileFacts {
        parse_error: Some("syntax error"),
        ..Default::default()
    };
    let broken_args = call_arguments(broken, 0);
    assert!(broken_args.values.is_none() && broken_args.absent.is_none());

    let empty_args = call_arguments(RateLimitFileFacts::default(), 0);
    assert!(empty_args.values.is_none() && empty_args.absent.is_none());

    let unsafe_module = TypeScriptModuleFacts {
        diagnostics: vec![ModuleDiagnostic {
            kind: "dynamic".to_string(),
            message: "eval".to_string(),
            span: None,
        }],
        ..TypeScriptModuleFacts::default()
    };
    let unsafe_args = call_arguments(
        RateLimitFileFacts {
            module_bindings: Some(&unsafe_module),
            ..Default::default()
        },
        0,
    );
    assert!(unsafe_args.values.is_none() && unsafe_args.absent.is_none());
}
