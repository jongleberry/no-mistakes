use anyhow::{ensure, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use rustc_hash::FxHashSet;
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct RetryOptions {
    /// Maximum additional attempts, including inherited Bun test.retry defaults.
    pub max_retries: u64,
    pub allowlist: Vec<AllowEntry>,
    pub test_commands: Vec<Vec<String>>,
    pub files: Vec<String>,
    pub fixtures: Vec<FixtureExportEntry>,
}

impl RetryOptions {
    pub fn factory_files(&self) -> Result<GlobMatcher> {
        ensure!(
            self.files.iter().all(|glob| !glob.trim().is_empty()),
            "test-no-retries: options.files entries must be nonempty globs"
        );
        GlobMatcher::new(&self.files, "test-no-retries options.files")
    }
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SerialOptions {
    pub allowlist: Vec<AllowEntry>,
    pub fixtures: Vec<FixtureExportEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureExportEntry {
    module: String,
    export: String,
}

pub fn compile_fixtures(
    id: &str,
    entries: Vec<FixtureExportEntry>,
) -> Result<FxHashSet<(String, String)>> {
    let mut fixtures = FxHashSet::default();
    for (index, entry) in entries.into_iter().enumerate() {
        let field = format!("{id}: fixtures[{index}]");
        let module = entry.module.trim().trim_start_matches("./");
        ensure!(
            !module.is_empty()
                && !Path::new(module).is_absolute()
                && !module.contains('\\')
                && !module.contains(':')
                && !module.split('/').any(|component| component == ".."),
            "{field}: module must be a non-empty repository-relative path"
        );
        let export = entry.export.trim();
        ensure!(!export.is_empty(), "{field}: export must not be blank");
        fixtures.insert((module.to_string(), export.to_string()));
    }
    Ok(fixtures)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllowEntry {
    path: Option<String>,
    project: Option<String>,
    reason: String,
}

pub enum Selector {
    Path(globset::GlobMatcher),
    Project(String),
}

impl Selector {
    pub fn matches(&self, path: &str, project: Option<&str>) -> bool {
        match self {
            Self::Path(pattern) => pattern.is_match(path),
            Self::Project(name) => Some(name.as_str()) == project,
        }
    }

    /// The path as written, or nothing for a project.
    pub fn path(&self) -> &str {
        match self {
            Self::Path(pattern) => pattern.glob().glob(),
            Self::Project(_) => "",
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Path(pattern) => format!("path: {}", pattern.glob().glob()),
            Self::Project(name) => format!("project: {name}"),
        }
    }
}

pub struct Allowlist {
    pub selectors: Vec<Selector>,
    pub paths: GlobSet,
    pub projects: BTreeSet<String>,
}

impl Allowlist {
    pub fn compile(id: &str, entries: Vec<AllowEntry>) -> Result<Self> {
        let mut selectors = Vec::new();
        let mut paths = GlobSetBuilder::new();
        let mut projects = BTreeSet::new();
        for (index, entry) in entries.into_iter().enumerate() {
            let field = format!("{id}: allowlist[{index}]");
            ensure!(
                !entry.reason.trim().is_empty(),
                "{field}: reason must not be blank"
            );
            match (entry.path, entry.project) {
                (Some(path), None) => {
                    let path = path.trim().trim_start_matches("./");
                    ensure!(
                        !path.is_empty()
                            && !Path::new(path).is_absolute()
                            && !path.contains('\\')
                            && !path.contains(':')
                            && !path.split('/').any(|component| component == ".."),
                        "{field}: path must be a non-empty repository-relative glob"
                    );
                    let glob =
                        Glob::new(path).map_err(|error| anyhow::anyhow!("{field}: {error}"))?;
                    selectors.push(Selector::Path(glob.compile_matcher()));
                    paths.add(glob);
                }
                (None, Some(project)) if !project.trim().is_empty() => {
                    selectors.push(Selector::Project(project.trim().to_string()));
                    projects.insert(project.trim().to_string());
                }
                _ => anyhow::bail!("{field}: provide exactly one non-empty path or project"),
            }
        }
        Ok(Self {
            selectors,
            paths: paths.build()?,
            projects,
        })
    }
}

pub fn validate_test_commands(commands: &[Vec<String>]) -> Result<()> {
    for (index, command) in commands.iter().enumerate() {
        ensure!(
            !command.is_empty() && command.iter().all(|word| !word.trim().is_empty()),
            "test-no-retries: testCommands[{index}] must be a non-empty literal argv prefix"
        );
    }
    Ok(())
}

pub fn validate_test_no_retries(options: RetryOptions) -> Result<()> {
    validate_test_commands(&options.test_commands)?;
    options.factory_files()?;
    Allowlist::compile(crate::ids::TEST_NO_RETRIES, options.allowlist)?;
    compile_fixtures(crate::ids::TEST_NO_RETRIES, options.fixtures)?;
    Ok(())
}

pub fn validate_playwright_no_serial(options: SerialOptions) -> Result<()> {
    Allowlist::compile(crate::ids::PLAYWRIGHT_NO_SERIAL, options.allowlist)?;
    compile_fixtures(crate::ids::PLAYWRIGHT_NO_SERIAL, options.fixtures)?;
    Ok(())
}
