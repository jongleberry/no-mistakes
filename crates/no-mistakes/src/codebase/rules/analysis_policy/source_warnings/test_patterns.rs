use super::{relative_slash_path, NoMistakesConfig, Path, PathBuf};
use globset::{Glob, GlobSetBuilder};
use no_mistakes_rule_kernel::{
    paths::{runner_glob, without_dot_slash},
    workspace_glob::VitestGlobSet,
};

struct Pattern<'a> {
    field: String,
    raw: &'a str,
    glob: Glob,
    vitest: bool,
}

pub(super) fn unmatched(root: &Path, config: &NoMistakesConfig, files: &[PathBuf]) -> Vec<String> {
    let patterns = configured(config);
    if patterns.is_empty() {
        return Vec::new();
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in &patterns {
        builder.add(pattern.glob.clone());
    }
    // A diagnostic must never reject an otherwise usable configuration.
    let Ok(set) = builder.build() else {
        return Vec::new();
    };
    let mut matched = vec![false; patterns.len()];
    let mut indices = Vec::new();
    for file in files {
        set.matches_into(relative_slash_path(root, file), &mut indices);
        for &index in &indices {
            matched[index] = true;
        }
    }
    patterns
        .into_iter()
        .zip(matched)
        .filter(|(_, matched)| !matched)
        .filter_map(|(pattern, _)| pattern.warning(root, files))
        .collect()
}

impl Pattern<'_> {
    fn warning(self, root: &Path, files: &[PathBuf]) -> Option<String> {
        let Pattern {
            field, raw, vitest, ..
        } = self;
        // Vitest discovery also accepts grouped alternatives and brace ranges.
        if vitest {
            let matcher = VitestGlobSet::build(&[raw.to_owned()]).ok()?;
            if files
                .iter()
                .any(|file| matcher.is_match(&relative_slash_path(root, file)))
            {
                return None;
            }
        }
        Some(format!(
            "{field}: `{raw}` matches no visible files. Check the pattern if you expected a match."
        ))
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
        let glob = match dialect {
            Dialect::Runner | Dialect::Vitest => runner_glob(path),
            Dialect::Paths => Glob::new(path),
        };
        if let Ok(glob) = glob {
            patterns.push(Pattern {
                field: format!("{field}[{index}]"),
                raw,
                glob,
                vitest: matches!(dialect, Dialect::Vitest),
            });
        }
    }
}
