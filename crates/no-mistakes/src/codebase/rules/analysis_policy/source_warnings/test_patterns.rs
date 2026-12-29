use super::{relative_slash_path, NoMistakesConfig, Path, PathBuf};
use globset::{Glob, GlobSetBuilder};
use no_mistakes_rule_kernel::{
    paths::{runner_glob, without_dot_slash},
    workspace_glob::VitestGlobSet,
};

struct Pattern<'a> {
    field: String,
    raw: &'a str,
    matcher: Matcher,
}

enum Matcher {
    General(Glob),
    Vitest(VitestGlobSet),
    Invalid,
}

pub(super) fn unmatched(root: &Path, config: &NoMistakesConfig, files: &[PathBuf]) -> Vec<String> {
    let mut warnings = Vec::new();
    for (name, project) in &config.projects {
        warn_dialect(
            &mut warnings,
            &format!("projects.{name}"),
            &project.include,
            &project.exclude,
        );
    }
    for (index, command) in config.checks.commands.iter().enumerate() {
        warn_dialect(
            &mut warnings,
            &format!("checks.commands[{index}]"),
            &command.include,
            &command.exclude,
        );
    }
    let patterns = configured(config);
    if patterns.is_empty() {
        return warnings;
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
            Matcher::Invalid => {}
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
        let Pattern { field, raw, matcher } = pattern;
        let reason = match matcher {
            Matcher::Invalid => "could not be read. Check the pattern syntax.",
            Matcher::Vitest(_) => "matches no visible files in Vitest test planning. Check the pattern if you expected a match.",
            Matcher::General(_) if set.is_none() => continue,
            Matcher::General(_) => "matches no visible files. Check the pattern if you expected a match.",
        };
        warnings.push(format!("{field}: `{raw}` {reason}"));
    }
    warnings
}

fn warn_dialect(warnings: &mut Vec<String>, field: &str, include: &[String], exclude: &[String]) {
    for (key, values) in [("include", include), ("exclude", exclude)] {
        for (index, raw) in values.iter().enumerate() {
            let path = without_dot_slash(raw);
            let advice = if path.starts_with('!') {
                "treats `!` literally. Use separate include and exclude patterns."
            } else if key == "exclude" && path.ends_with('/') {
                "does not exclude descendants. End the pattern with `/**` to exclude the subtree."
            } else {
                continue;
            };
            warnings.push(format!("{field}.{key}[{index}]: `{raw}` {advice}"));
        }
    }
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
        if path.starts_with('!') && !path.starts_with("!(") {
            continue;
        }
        let matcher = match dialect {
            Dialect::Runner => runner_glob(path).map(Matcher::General).ok(),
            Dialect::Paths => Glob::new(path).map(Matcher::General).ok(),
            Dialect::Vitest => VitestGlobSet::build(std::slice::from_ref(raw))
                .map(Matcher::Vitest)
                .ok(),
        };
        patterns.push(Pattern {
            field: format!("{field}[{index}]"),
            raw,
            matcher: matcher.unwrap_or(Matcher::Invalid),
        });
    }
}
