use super::supports_export;

// Every Kit 2 release has open advisories, so a fixture manifest naming one
// raises security alerts. The Kit 2 ranges are checked here instead.
#[test]
fn kit_major_decides_which_params_exports_are_loaded() {
    for (specifier, matcher, params) in [
        ("^2.70.0", true, false),
        ("^3.7.0", false, true),
        (">=2", true, true),
        ("*", true, true),
        ("catalog:", true, true),
    ] {
        assert_eq!(supports_export("match", specifier), matcher, "{specifier}");
        assert_eq!(
            supports_export("handleValidationError", specifier),
            matcher,
            "{specifier}"
        );
        assert_eq!(supports_export("params", specifier), params, "{specifier}");
        assert!(supports_export("load", specifier), "{specifier}");
    }
}
