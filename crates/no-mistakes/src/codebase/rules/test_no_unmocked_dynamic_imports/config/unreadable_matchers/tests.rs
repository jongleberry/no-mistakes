use super::visit::{unreadable, Matcher};
use std::path::{Path, PathBuf};

fn matchers(source: &str) -> Vec<Matcher> {
    unreadable(Path::new("jest.config.ts"), source)
}

fn read(source: &str) -> Vec<(&'static str, usize)> {
    matchers(source)
        .iter()
        .map(|matcher| (matcher.key, matcher.line))
        .collect()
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
        assert_eq!(read(source), [], "{source}");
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
        (r#"export default { "testRegex": make() };"#, "testRegex"),
    ] {
        assert_eq!(read(source), [(key, 1)], "{source}");
    }
}

#[test]
fn assigned_matchers_are_unreadable_also_as_literals() {
    for (source, key) in [
        ("config.testMatch = patterns;", "testMatch"),
        (r#"config.testMatch = ["**/*.check.ts"];"#, "testMatch"),
        ("module.exports.testRegex = /a/;", "testRegex"),
        (r#"config["testRegex"] = "a";"#, "testRegex"),
    ] {
        assert_eq!(read(source), [(key, 1)], "{source}");
    }
}

/// The rule page names these limits.
#[test]
fn a_config_from_elsewhere_is_not_reported() {
    for source in [
        r#"module.exports = require("./jest.base");"#,
        "export default makeConfig();",
        "config[key] = patterns;",
    ] {
        assert_eq!(read(source), [], "{source}");
    }
}

#[test]
fn every_unreadable_matcher_of_a_config_is_found_in_order() {
    let source = "export default { projects: [\n  { testMatch: a },\n  { testRegex: b },\n] };";

    assert_eq!(read(source), [("testMatch", 2), ("testRegex", 3)]);
}

#[test]
fn a_matcher_applies_to_the_folder_that_the_root_dirs_name() {
    for (source, folder) in [
        ("export default { testMatch: a };", Some("/repo/config")),
        (
            r#"export default { rootDir: "..", testMatch: a };"#,
            Some("/repo/config/.."),
        ),
        (
            r#"export default { rootDir: "..", projects: [{ rootDir: "<rootDir>/web", testMatch: a }] };"#,
            Some("/repo/config/web"),
        ),
        (
            r#"export default { rootDir: "..", projects: [{ rootDir: "web", testMatch: a }] };"#,
            Some("/repo/config/../web"),
        ),
        (
            r#"export default { rootDir: "web", projects: [{ testMatch: a }] };"#,
            Some("/repo/config"),
        ),
        (
            r#"export default { globals: { rootDir: "x" }, testMatch: a };"#,
            Some("/repo/config"),
        ),
        (
            r#"export default { rootDir: path.resolve(__dirname, ".."), testMatch: a };"#,
            None,
        ),
        ("export default { rootDir, testMatch: a };", None),
        ("config.testMatch = a;", Some("/repo/config")),
        (
            r#"const config = { rootDir: ".." }; config.testMatch = a;"#,
            None,
        ),
        (r#"config.testMatch = a; config.rootDir = "..";"#, None),
    ] {
        let found = matchers(source);
        let actual = found[0].folder(Path::new("/repo/config"));

        assert_eq!(actual, folder.map(PathBuf::from), "{source}");
    }
}
