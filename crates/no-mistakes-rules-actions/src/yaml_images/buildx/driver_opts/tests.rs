use super::{parse_bool, DriverOpts};

#[test]
fn parses_go_bool_forms() {
    for value in ["1", "t", "T", "TRUE", "true", "True"] {
        assert_eq!(parse_bool(value), Some(true), "{value}");
    }
    for value in ["0", "f", "F", "FALSE", "false", "False"] {
        assert_eq!(parse_bool(value), Some(false), "{value}");
    }
    for value in ["yes", "no", "on", "off", ""] {
        assert_eq!(parse_bool(value), None, "{value}");
    }
}

#[test]
fn rootless_false_still_selects_the_rootless_default() {
    let mut opts = DriverOpts::default();
    opts.add("rootless=false");
    assert!(opts.rootless);
    assert!(opts.rootless_unreadable.is_empty());
}

#[test]
fn rootless_expression_is_unreadable() {
    let mut opts = DriverOpts::default();
    opts.add("rootless=${{ matrix.rootless_mode }}");
    assert_eq!(
        opts.rootless_unreadable,
        ["${{ matrix.rootless_mode }}".to_owned()]
    );
    assert!(opts.names_no_image());
    assert!(!opts.rootless_known());
}

#[test]
fn repeated_rootless_values_use_the_last_occurrence() {
    let mut opts = DriverOpts::default();
    opts.add("rootless=${{ matrix.rootless_mode }},rootless=true");
    assert!(opts.rootless_unreadable.is_empty());
    assert!(opts.rootless);
    assert!(opts.rootless_known());
}
