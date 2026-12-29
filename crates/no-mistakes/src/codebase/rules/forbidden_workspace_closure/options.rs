use crate::codebase::package_deps;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) packages: Vec<String>,
    pub(crate) forbidden: Vec<String>,
    pub(crate) dependency_types: Vec<String>,
    pub(crate) lockfile: Option<PathBuf>,
    pub(crate) lockfile_format: Option<crate::codebase::lockfile::policy::JsLockfileFormat>,
    pub(super) cargo: Option<super::cargo::Policy>,
}

impl Options {
    pub(in crate::codebase::rules) fn has_cargo(&self) -> bool {
        self.cargo.is_some()
    }
}

pub(in crate::codebase::rules) fn validate_rule(
    rule: &crate::config::v2::schema::RuleDef,
) -> anyhow::Result<()> {
    let options = rule.strict_rule_options::<Options>()?;
    let path = crate::config::source_locations::ConfigPath::default().key("options");
    if options.lockfile_format.is_some() && (options.lockfile.is_none() || options.has_cargo()) {
        return Err(crate::config::v2::schema::invalid_option(
            rule,
            path.key("lockfileFormat"),
            format_args!("requires options.lockfile and cannot be used with options.cargo"),
        ));
    }
    for (index, pattern) in options.forbidden.iter().enumerate() {
        globset::Glob::new(pattern).map_err(|error| {
            crate::config::v2::schema::invalid_option(
                rule,
                path.clone().key("forbidden").index(index),
                format_args!("invalid glob: {error}"),
            )
        })?;
    }
    Ok(())
}

pub(super) fn dependency_types(opts: &Options) -> std::result::Result<Vec<&str>, String> {
    if opts.dependency_types.is_empty() {
        return Ok(package_deps::PRODUCTION_DEPENDENCY_FIELDS.to_vec());
    }
    let mut validated = Vec::new();
    for field in &opts.dependency_types {
        if !package_deps::ALL_DEPENDENCY_FIELDS.contains(&field.as_str()) {
            return Err(format!(
                "dependencyTypes supports dependencies, devDependencies, peerDependencies, and optionalDependencies only; unsupported dependency type '{field}'"
            ));
        }
        validated.push(field.as_str());
    }
    Ok(validated)
}
