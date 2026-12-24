use super::first_unreadable;
use std::path::Path;

fn read(source: &str) -> Option<(&'static str, usize)> {
    first_unreadable(Path::new("jest.config.ts"), source)
}

#[test]
fn literal_patterns_are_readable() {
    for source in [
        r#"export default { testMatch: "**/*.check.ts" };"#,
        r#"export default { testMatch: ["**/*.check.ts"] as const };"#,
        r#"export default { testRegex: /\.check\.ts$/ };"#,
        r#"export default { testRegex: ["a", /b/] };"#,
        r#"export default { preset: "ts-jest", ...base };"#,
    ] {
        assert_eq!(read(source), None, "{source}");
    }
}

#[test]
fn other_matcher_values_are_unreadable() {
    for (source, key) in [
        ("export default { testMatch: patterns };", "testMatch"),
        ("export default { testMatch };", "testMatch"),
        ("export default { testMatch: [...patterns] };", "testMatch"),
        (r#"export default { testMatch: ["a", b] };"#, "testMatch"),
        ("export default { testMatch: /a/ };", "testMatch"),
        ("export default { testRegex: suffix };", "testRegex"),
        (
            r#"export default { "testRegex": make() };"#,
            "testRegex",
        ),
    ] {
        assert_eq!(read(source), Some((key, 1)), "{source}");
    }
}

#[test]
fn only_the_first_unreadable_matcher_of_a_config_is_named() {
    let source = "export default { projects: [\n  { testMatch: a },\n  { testRegex: b },\n] };";

    assert_eq!(read(source), Some(("testMatch", 2)));
}
