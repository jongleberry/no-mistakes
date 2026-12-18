use super::RULE_ID;
use anyhow::Result;
use globset::{GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::validate_options::{invalid, nonblank, option, repository_glob};
use serde::Deserialize;

fn default_dockerfile_globs() -> Vec<String> {
    vec!["**/Dockerfile".to_owned(), "**/Dockerfile.*".to_owned()]
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub allowed_registries: Vec<String>,
    pub(crate) require_digest: bool,
    pub allowed_expressions: Vec<String>,
    #[serde(default = "default_dockerfile_globs")]
    pub(crate) dockerfile_globs: Vec<String>,
    pub(crate) exclude_paths: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allowed_registries: Vec::new(),
            require_digest: false,
            allowed_expressions: Vec::new(),
            dockerfile_globs: default_dockerfile_globs(),
            exclude_paths: Vec::new(),
        }
    }
}

pub struct CompiledOptions {
    pub(super) allowed_registries: Vec<String>,
    pub(super) require_digest: bool,
    pub(super) allowed_expressions: Vec<String>,
    pub(super) dockerfile_globs: GlobSet,
    pub(super) exclude_paths: GlobSet,
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    compile(options).map(|_| ())
}

pub fn compile(options: Options) -> Result<CompiledOptions> {
    if options.allowed_registries.is_empty() {
        return Err(invalid(
            RULE_ID,
            option("allowedRegistries"),
            "must contain at least one allowed registry prefix",
        ));
    }
    let mut allowed_registries = Vec::with_capacity(options.allowed_registries.len());
    for (index, entry) in options.allowed_registries.iter().enumerate() {
        nonblank(RULE_ID, option("allowedRegistries").index(index), entry)?;
        let trimmed = entry.trim();
        if trimmed.contains("://") {
            return Err(invalid(
                RULE_ID,
                option("allowedRegistries").index(index),
                "must be a registry host or repository prefix without a URL scheme (omit `https://` or `docker://`)",
            ));
        }
        allowed_registries.push(trimmed.to_owned());
    }

    let mut allowed_expressions = Vec::with_capacity(options.allowed_expressions.len());
    for (index, entry) in options.allowed_expressions.iter().enumerate() {
        nonblank(RULE_ID, option("allowedExpressions").index(index), entry)?;
        allowed_expressions.push(entry.trim().to_owned());
    }

    let dockerfile_globs = compile_globs("dockerfileGlobs", &options.dockerfile_globs)?;
    let exclude_paths = compile_globs("excludePaths", &options.exclude_paths)?;

    Ok(CompiledOptions {
        allowed_registries,
        require_digest: options.require_digest,
        allowed_expressions,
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

#[cfg(test)]
mod tests;

impl CompiledOptions {
    /// Whether the scan evaluates images in `rel` for this application.
    pub fn scans_file(&self, rel: &str, explicit_dockerfile_globs: bool) -> bool {
        if self.exclude_paths.is_match(rel) {
            return false;
        }
        crate::rules::workflow_files::gha_kind(rel).is_some()
            || ((explicit_dockerfile_globs || !rel.ends_with(".dockerignore"))
                && self.dockerfile_globs.is_match(rel))
    }
}
