#[test]
fn key_line_helpers_cover_fallbacks_and_quoted_yaml() {
    use super::keys::{
        json_key_line, json_nested_key_line, json_quoted_key_after, yaml_top_level_key_line,
    };
    assert_eq!(
        yaml_top_level_key_line("packages:\n  overrides: 1\n", "overrides"),
        1
    );
    assert_eq!(yaml_top_level_key_line("\toverrides: 1\n", "overrides"), 1);
    assert_eq!(
        yaml_top_level_key_line("\"overrides\": 1\n", "overrides"),
        1
    );
    assert_eq!(yaml_top_level_key_line("overrides:\n", "overrides"), 1);
    assert_eq!(json_key_line("{\"name\":\"app\"}\n", "overrides"), 1);
    assert_eq!(
        json_nested_key_line("{\"name\":\"app\"}\n", "pnpm", "overrides"),
        1
    );
    assert_eq!(
        json_nested_key_line("{\"pnpm\":{}}\n", "pnpm", "overrides"),
        1
    );
    assert_eq!(json_quoted_key_after("{}", "\"x\"", 99), None);
}
