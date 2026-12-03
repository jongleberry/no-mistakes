use super::RULE_ID;
use crate::codebase::rules::file_matching::repository_glob;
use crate::codebase::rules::validate_options::checks::{invalid, nonblank, option};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use globset::{GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::collections::BTreeSet;

fn default_dockerfile_globs() -> Vec<String> {
    vec!["**/Dockerfile".to_owned(), "**/Dockerfile.*".to_owned()]
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    pub(crate) allowed_registries: Vec<String>,
    pub(crate) require_digest: bool,
    pub(crate) allowed_expressions: Vec<String>,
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

pub(super) struct CompiledOptions {
    pub(super) allowed_registries: Vec<String>,
    pub(super) require_digest: bool,
    pub(super) allowed_expressions: BTreeSet<String>,
    pub(super) dockerfile_globs: GlobSet,
    pub(super) exclude_paths: GlobSet,
}

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    compile(options).map(|_| ())
}

pub(super) fn compile(options: Options) -> Result<CompiledOptions> {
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

    let mut allowed_expressions = BTreeSet::new();
    for (index, entry) in options.allowed_expressions.iter().enumerate() {
        nonblank(RULE_ID, option("allowedExpressions").index(index), entry)?;
        allowed_expressions.insert(entry.trim().to_owned());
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests {
    use super::*;

    #[test]
    fn repository_relative_image_globs_accept_dot_slash() {
        let opts = compile(Options {
            allowed_registries: vec!["ghcr.io".to_owned()],
            dockerfile_globs: vec!["./docker/Dockerfile".to_owned()],
            exclude_paths: vec!["./docker/vendor/**".to_owned()],
            ..Options::default()
        }).unwrap();
        assert!(opts.dockerfile_globs.is_match("docker/Dockerfile"));
        assert!(!opts.dockerfile_globs.is_match("nested/docker/Dockerfile"));
        assert!(opts.exclude_paths.is_match("docker/vendor/Dockerfile"));
    }
}
