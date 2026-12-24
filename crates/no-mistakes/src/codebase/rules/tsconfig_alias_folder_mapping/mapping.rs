use super::{
    build_path, make_finding, target_exists, target_matches, AliasMapping, Anchor, Options,
    RuleFinding,
};

/// What `alias` names below `prefix`: empty for the bare prefix, `None` when the
/// alias belongs to another prefix.
fn alias_suffix<'a>(alias: &'a str, prefix: &str) -> Option<&'a str> {
    if alias == prefix {
        return Some("");
    }
    alias.strip_prefix(prefix)?.strip_prefix('/')
}

fn expected_path(alias: &str, mapping: &AliasMapping, opts: &Options) -> Option<String> {
    let suffix = alias_suffix(alias, &mapping.prefix)?;
    Some(build_path(&[&opts.base_dir, &mapping.root, suffix]))
}

pub(super) fn check_alias(
    anchor: &Anchor,
    tsconfig_str: &str,
    line: usize,
    alias: &str,
    targets: &[String],
    opts: &Options,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut flagged: Vec<&str> = Vec::new();
    let targets: Vec<(&str, Option<String>)> = targets
        .iter()
        .map(|target| (target.as_str(), anchor.repo_path(target)))
        .collect();
    let matches = |expected: &str, repo_path: &Option<String>| {
        repo_path
            .as_deref()
            .is_some_and(|repo_path| target_matches(expected, repo_path))
    };
    let report = |message: String| {
        make_finding(tsconfig_str, line, &format!("{tsconfig_str}: {message}"))
    };

    // Check alias → target direction
    for mapping in &opts.mappings {
        let Some(expected) = expected_path(alias, mapping, opts) else {
            continue;
        };
        for (target, repo_path) in &targets {
            if !matches(&expected, repo_path) {
                let spelling = anchor.spelling(&expected);
                findings.push(report(format!(
                    "{alias} must target {spelling}, not {target}"
                )));
                flagged.push(target);
            } else if opts.check_exists
                && !repo_path
                    .as_deref()
                    .is_some_and(|path| target_exists(&anchor.root, &expected, path))
            {
                findings.push(report(format!(
                    "{alias} targets {target}, which does not exist on disk"
                )));
                flagged.push(target);
            }
        }
    }

    // An alias with a right target for its own prefix may also point elsewhere.
    let valid = opts.mappings.iter().any(|mapping| {
        expected_path(alias, mapping, opts).is_some_and(|expected| {
            targets
                .iter()
                .any(|(_, repo_path)| matches(&expected, repo_path))
        })
    });

    // Check target → alias direction
    for mapping in &opts.mappings {
        if valid || alias_suffix(alias, &mapping.prefix).is_some() {
            continue;
        }
        let folder = format!("{}/", build_path(&[&opts.base_dir, &mapping.root]));
        for (target, repo_path) in &targets {
            let belongs = repo_path
                .as_deref()
                .is_some_and(|path| path.starts_with(&folder));
            if belongs && !flagged.contains(target) {
                findings.push(report(format!(
                    "{alias} must use prefix {}, not target {target} directly",
                    mapping.prefix
                )));
                flagged.push(target);
            }
        }
    }

    findings
}
