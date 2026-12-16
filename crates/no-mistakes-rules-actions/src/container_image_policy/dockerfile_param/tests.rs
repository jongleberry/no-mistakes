use super::{expand_param_value, matching_brace, ArgScope, ExpandError};

#[test]
fn modifier_boundaries_follow_quotes_and_restore_the_outer_quote() {
    for source in [
        r#"'tag}suffix'}"#,
        r#""tag\"}suffix"}"#,
        r#""${INNER:-release}"}"#,
    ] {
        assert_eq!(
            matching_brace(source.as_bytes()),
            Some(source.len() - 1),
            "{source}"
        );
    }
    for source in [r#"'unterminated}"#, r#"name\}suffix}"#] {
        assert_eq!(matching_brace(source.as_bytes()), None, "{source}");
    }

    let scope = ArgScope::default();
    assert_eq!(
        expand_param_value(r#"${TAG:-"${INNER:-release}"}"#, &scope, None),
        Ok("release".to_owned())
    );
    assert!(matches!(
        expand_param_value(r#"${TAG:-'unterminated}"#, &scope, None),
        Err(ExpandError::Unresolved(_))
    ));
}
