use super::dialect::warn_dialect;
use super::{relative_slash_path, NoMistakesConfig, Path, PathBuf};
use globset::{Glob, GlobSetBuilder};
use no_mistakes_rule_kernel::{
    paths::{runner_glob, without_dot_slash},
    workspace_glob::VitestGlobSet,
};

use std::collections::BTreeMap;

struct Pattern<'a> {
    field: String,
    index: usize,
    raw: &'a str,
    matcher: Matcher,
}

enum Matcher {
    General(Glob),
    Vitest(VitestGlobSet),
    LiteralBang,
    Invalid,
}

pub(super) fn unmatched(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    warnings: &mut Vec<String>,
) -> BTreeMap<String, usize> {
    let mut diagnosed = BTreeMap::new();
    for (name, project) in &config.projects {
        warn_dialect(
            warnings,
            &format!("projects.{name}"),
            &project.include,
            &project.exclude,
        );
    }
    for (index, command) in config.checks.commands.iter().enumerate() {
        warn_dialect(
            warnings,
            &format!("checks.commands[{index}]"),
            &command.include,
            &command.exclude,
        );
    }
    let patterns = configured(config);
    if patterns.is_empty() {
        return diagnosed;
    }
    let mut builder = GlobSetBuilder::new();
    let mut general = Vec::new();
    let mut vitest = Vec::new();
    for (index, pattern) in patterns.iter().enumerate() {
        match &pattern.matcher {
            Matcher::General(glob) => {
                builder.add(glob.clone());
                general.push(index);
            }
            Matcher::Vitest(set) => vitest.push((index, set)),
            Matcher::Invalid | Matcher::LiteralBang => {}
        }
    }
    // A combined set can exceed its size limit even for valid patterns.
    let set = builder.build().ok();
    let mut matched = vec![false; patterns.len()];
    let mut indices = Vec::new();
    for file in files {
        let path = relative_slash_path(root, file);
        if let Some(set) = &set {
            set.matches_into(&path, &mut indices);
            for &index in &indices {
                matched[general[index]] = true;
            }
        }
        vitest.retain(|&(index, matcher)| {
            matched[index] = matcher.is_match(&path);
            !matched[index]
        });
    }
    for (pattern, found) in patterns.into_iter().zip(matched) {
        if found {
            continue;
        }
        let Pattern {
            field,
            index,
            raw,
            matcher,
        } = pattern;
        let reason = match matcher {
            Matcher::LiteralBang => "treats `!` literally. This pattern does not subtract files.",
            Matcher::Invalid => "could not be read. Check the pattern syntax.",
            Matcher::Vitest(_) => "matches no visible files in Vitest test planning. Check the pattern if you expected a match.",
            Matcher::General(_) if set.is_none() => continue,
            Matcher::General(_) => "matches no visible files. Check the pattern if you expected a match.",
        };
        warnings.push(format!("{field}[{index}]: `{raw}` {reason}"));
        *diagnosed.entry(field).or_default() += 1;
    }
    diagnosed
}

enum Dialect {
    Runner,
    Vitest,
    Paths,
}

fn configured(config: &NoMistakesConfig) -> Vec<Pattern<'_>> {
    let tests = &config.tests;
    let mut patterns = Vec::new();
    for (runner, projects) in [
        ("bun", &tests.bun.projects),
        ("jest", &tests.jest.projects),
        ("node", &tests.node.projects),
        ("playwright", &tests.playwright.projects),
        ("swift", &tests.swift.projects),
        ("vitest", &tests.vitest.projects),
    ] {
        for (name, project) in projects {
            let dialect = if runner == "vitest" {
                Dialect::Vitest
            } else {
                Dialect::Runner
            };
            add(
                &mut patterns,
                format!("tests.{runner}.projects.{name}.include"),
                &project.include,
                dialect,
            );
        }
    }
    for (name, project) in &tests.dotnet.projects {
        // MSBuild can identify a test project even when the test flag is unset.
        add(
            &mut patterns,
            format!("tests.dotnet.projects.{name}.include"),
            &project.include,
            Dialect::Runner,
        );
    }
    add(
        &mut patterns,
        "tests.playwright.testInclude".into(),
        &tests.playwright.test_include,
        Dialect::Paths,
    );
    add(
        &mut patterns,
        "tests.impact.alwaysIncludeTests".into(),
        &tests.impact.always_include_tests,
        Dialect::Paths,
    );
    for (name, category) in &config.changes.categories {
        add(
            &mut patterns,
            format!("changes.categories.{name}.tests"),
            &category.tests,
            Dialect::Paths,
        );
    }
    patterns
}

fn add<'a>(patterns: &mut Vec<Pattern<'a>>, field: String, values: &'a [String], dialect: Dialect) {
    for (index, raw) in values.iter().enumerate() {
        let path = without_dot_slash(raw);
        if !matches!(dialect, Dialect::Paths) && path.starts_with('!') && !path.starts_with("!(") {
            continue;
        }
        let matcher = match dialect {
            Dialect::Runner => runner_glob(path).map(Matcher::General).ok(),
            Dialect::Paths if path.starts_with('!') => Some(Matcher::LiteralBang),
            Dialect::Paths => Glob::new(path).map(Matcher::General).ok(),
            Dialect::Vitest => VitestGlobSet::build(std::slice::from_ref(raw))
                .map(Matcher::Vitest)
                .ok(),
        };
        patterns.push(Pattern {
            field: field.clone(),
            index,
            raw,
            matcher: matcher.unwrap_or(Matcher::Invalid),
        });
    }
}
