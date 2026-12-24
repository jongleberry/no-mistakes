use no_mistakes_rule_kernel::paths::{
    after_directory, glob_below_directory, glob_in_directory, rebase_glob, relative_slash_path,
    split_glob_directory,
};
use std::path::Path;

#[test]
fn a_directory_joined_to_a_glob_names_only_itself() {
    for (directory, twin) in [
        ("app/plain", "app/plains"),
        ("app/[slug]", "app/s"),
        ("app/[user-id]", "app/u"),
        ("app/[...rest]", "app/r"),
        ("app/[[...rest]]", "app/r]"),
        ("app/(group)", "app/group"),
        ("app/{a,b}", "app/a"),
        ("app/a*?", "app/abc"),
        ("app/\\[a]", "app/[a]"),
    ] {
        let glob = glob_in_directory(directory, "posts/*.md");
        let matcher = globset::Glob::new(&glob).unwrap().compile_matcher();
        assert!(
            matcher.is_match(format!("{directory}/posts/a.md")),
            "{glob}"
        );
        assert!(
            !matcher.is_match(format!("{directory}/posts/a.txt")),
            "{glob}"
        );
        assert!(!matcher.is_match(format!("{twin}/posts/a.md")), "{glob}");
    }
    assert_eq!(
        glob_in_directory("app/web", "[ab]/*.ts"),
        "app/web/[ab]/*.ts"
    );
    assert_eq!(
        glob_below_directory("app/web", "app/web/*.ts"),
        "app/web/*.ts"
    );
    assert_eq!(
        glob_below_directory("app/web", "app/website/*.ts"),
        "app/web/app/website/*.ts"
    );
    assert_eq!(
        glob_below_directory("app/[a]", "app/[a]/*.ts"),
        "app/[[]a[]]/*.ts"
    );
}

#[test]
fn a_pattern_repeats_a_directory_only_at_a_path_boundary() {
    for (pattern, rest) in [
        ("app/[a]", Some("")),
        ("app/[a]/*.ts", Some("/*.ts")),
        ("app/[a]b/*.ts", None),
        ("app/a/*.ts", None),
    ] {
        assert_eq!(after_directory("app/[a]", pattern), rest, "{pattern}");
    }
}

#[test]
fn a_glob_keeps_its_directory_as_a_path() {
    let split = |directory: &str, pattern: &str| {
        split_glob_directory(Path::new(directory), pattern)
            .map(|(directory, rest)| (relative_slash_path(Path::new(""), &directory), rest))
    };
    let found = |directory: &str, rest: &str| Some((directory.to_string(), rest.to_string()));
    assert_eq!(split("/r/[a]", "*.md"), found("/r/[a]", "*.md"));
    assert_eq!(split("/r/[a]", "./x/*.md"), found("/r/[a]", "x/*.md"));
    assert_eq!(
        split("/r/[a]/b", "./../../x/[c].md"),
        found("/r", "x/[c].md")
    );
    assert_eq!(split("/r", "../../x"), None);

    let rebase = |base: &str, pattern: &str| rebase_glob(Path::new("/r"), Path::new(base), pattern);
    assert_eq!(rebase("/r", "./src/*.ts"), "src/*.ts");
    assert_eq!(rebase("/r/a/b", "../src/*.ts"), "a/src/*.ts");
    assert_eq!(rebase("/r/[a]/b", "../src/*.ts"), "[[]a[]]/src/*.ts");
    assert_eq!(rebase("/r", "../../x/*.ts"), "../../x/*.ts");
}
