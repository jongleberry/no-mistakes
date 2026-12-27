use super::{glob_includes, GlobRule, ImportGlob};
use std::path::{Path, PathBuf};

#[test]
fn shared_glob_base_limits_visible_candidates_without_losing_other_roots() {
    let mut files = super::GraphFiles::from_files(
        ["a/a.ts", "b/a.ts", "b/hidden.ts", "c/a.ts"]
            .map(PathBuf::from)
            .to_vec(),
    );
    files.visible[2] = 0;
    let rule = |base: &str, negative| GlobRule {
        base: PathBuf::from(base),
        matcher: ImportGlob::new("*.ts").unwrap(),
        negative,
    };
    let mut rules = vec![rule("b", false), rule("a", true)];
    let candidates = |rules: &[GlobRule]| {
        super::glob_candidates(&files, rules)
            .map(PathBuf::as_path)
            .collect::<Vec<_>>()
    };
    if !no_mistakes_invocation::platform::path::is_windows_host() {
        assert_eq!(candidates(&rules), [Path::new("b/a.ts")]);
    }
    rules.push(rule("c", false));
    let matched = candidates(&rules)
        .into_iter()
        .filter(|target| glob_includes(&rules, target, false))
        .collect::<Vec<_>>();
    assert_eq!(matched, [Path::new("b/a.ts"), Path::new("c/a.ts")]);
    assert!(candidates(&rules[1..2]).is_empty());
}
