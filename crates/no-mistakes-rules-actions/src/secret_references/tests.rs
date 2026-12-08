use super::collect;

#[test]
fn ignores_spaced_property_dereference_while_keeping_leading_space_secrets() {
    assert!(collect("${{ steps.foo.outputs . secrets.NAME }}", false).is_empty());
    assert!(collect("${{ load-secrets.NAME }}", false).is_empty());
    assert!(collect("${{ steps.foo.secrets.NAME }}", false).is_empty());
    let leading = collect("${{   secrets.NAME }}", false);
    assert_eq!(leading.len(), 1);
    assert_eq!(leading[0].name.as_deref(), Some("NAME"));
    let cmp = collect("${{ inputs.x == secrets.NAME }}", false);
    assert_eq!(cmp.len(), 1);
    assert_eq!(cmp[0].name.as_deref(), Some("NAME"));
    let bare = collect("secrets.NAME != ''", true);
    assert_eq!(bare.len(), 1);
    assert_eq!(bare[0].name.as_deref(), Some("NAME"));
}

#[test]
fn parses_hyphenated_secret_property_names_in_dot_and_bracket_notation() {
    let dot = collect("${{ secrets.access-token }}", false);
    assert_eq!(dot.len(), 1);
    assert_eq!(dot[0].name.as_deref(), Some("access-token"));
    let bracket = collect("${{ secrets['access-token'] }}", false);
    assert_eq!(bracket.len(), 1);
    assert_eq!(bracket[0].name.as_deref(), Some("access-token"));
}
