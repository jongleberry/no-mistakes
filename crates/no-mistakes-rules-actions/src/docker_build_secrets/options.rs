use super::RULE_ID;
use anyhow::Result;
use globset::{GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::validate_options::{invalid, nonblank, option, repository_glob};
use serde::Deserialize;
use std::collections::BTreeSet;

fn default_true() -> bool {
    true
}

fn default_build_push_actions() -> Vec<String> {
    vec!["docker/build-push-action".to_owned()]
}

fn default_dockerfile_globs() -> Vec<String> {
    vec!["**/Dockerfile".to_owned(), "**/Dockerfile.*".to_owned()]
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub secret_names: Vec<String>,
    #[serde(default = "default_true")]
    pub report_secret_expressions: bool,
    #[serde(default = "default_build_push_actions")]
    pub build_push_actions: Vec<String>,
    #[serde(default = "default_dockerfile_globs")]
    pub dockerfile_globs: Vec<String>,
    pub exclude_paths: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            secret_names: Vec::new(),
            report_secret_expressions: true,
            build_push_actions: default_build_push_actions(),
            dockerfile_globs: default_dockerfile_globs(),
            exclude_paths: Vec::new(),
        }
    }
}

pub struct CompiledOptions {
    pub secret_names: BTreeSet<String>,
    pub secret_names_lower: BTreeSet<String>,
    pub report_secret_expressions: bool,
    pub build_push_actions: Vec<String>,
    pub dockerfile_globs: GlobSet,
    pub exclude_paths: GlobSet,
}

impl CompiledOptions {
    #[must_use]
    pub fn is_inactive(&self) -> bool {
        self.secret_names.is_empty() && !self.report_secret_expressions
    }

    #[must_use]
    pub fn matches_build_push_action(&self, uses: &str) -> bool {
        let stripped = uses.trim().split('@').next().unwrap_or("");
        self.build_push_actions
            .iter()
            .any(|action| stripped.eq_ignore_ascii_case(action))
    }

    #[must_use]
    pub fn matches_secret_name(&self, name: &str) -> bool {
        self.secret_names.contains(name)
    }

    #[must_use]
    pub fn matches_secret_ref(&self, name: &str) -> bool {
        self.report_secret_expressions
            || self.secret_names_lower.contains(&name.to_ascii_lowercase())
    }
}

pub fn validate_options(options: &Options) -> Result<()> {
    compile_options(options).map(|_| ())
}

pub fn compile_options(options: &Options) -> Result<CompiledOptions> {
    let mut secret_names = BTreeSet::new();
    let mut secret_names_lower = BTreeSet::new();
    for (index, name) in options.secret_names.iter().enumerate() {
        nonblank(RULE_ID, option("secretNames").index(index), name)?;
        let trimmed = name.trim();
        if !is_valid_env_name(trimmed) {
            return Err(invalid(
                RULE_ID,
                option("secretNames").index(index),
                "must be an ASCII shell identifier matching `[A-Za-z_][A-Za-z0-9_]*`",
            ));
        }
        secret_names.insert(trimmed.to_owned());
        secret_names_lower.insert(trimmed.to_ascii_lowercase());
    }
    let mut build_push_actions = Vec::with_capacity(options.build_push_actions.len());
    for (index, action) in options.build_push_actions.iter().enumerate() {
        nonblank(RULE_ID, option("buildPushActions").index(index), action)?;
        let trimmed = action.trim();
        if trimmed.contains('@') || !trimmed.contains('/') {
            return Err(invalid(
                RULE_ID,
                option("buildPushActions").index(index),
                "must be an `owner/repo` action reference without an `@ref` suffix",
            ));
        }
        build_push_actions.push(trimmed.to_owned());
    }
    let dockerfile_globs = compile_globs("dockerfileGlobs", &options.dockerfile_globs)?;
    let exclude_paths = compile_globs("excludePaths", &options.exclude_paths)?;
    Ok(CompiledOptions {
        secret_names,
        secret_names_lower,
        report_secret_expressions: options.report_secret_expressions,
        build_push_actions,
        dockerfile_globs,
        exclude_paths,
    })
}

fn compile_globs(field: &str, patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for (index, pattern) in patterns.iter().enumerate() {
        nonblank(RULE_ID, option(field).index(index), pattern)?;
        let glob = repository_glob(pattern)
            .map_err(|error| invalid(RULE_ID, option(field).index(index), error))?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|error| invalid(RULE_ID, option(field), error))
}

pub(super) fn is_valid_env_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
