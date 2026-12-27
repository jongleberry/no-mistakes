use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{ConfigPath, OptionLocation};
use serde::Deserialize;

mod assign;
mod env;
mod judge;
mod runs;
mod url;
mod verify;
pub use no_mistakes_actions_engine::download_integrity::words;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_DOWNLOAD_INTEGRITY as RULE_ID;

pub(super) const DEFAULT_TRUSTED_HOSTS: &[&str] = &[
    "localhost",
    "127.0.0.1",
    "api.github.com",
    "objects.githubusercontent.com",
];

/// `trustedHosts` replaces the default list when present, including `[]`.
/// `downloadHelpers` adds command names beside `curl` and `wget`.
#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    trusted_hosts: Option<Vec<String>>,
    pub download_helpers: Vec<String>,
    pub shell_source_include: Vec<String>,
    pub strict_sequencing: bool,
    pub skip_annotation_scope: SkipAnnotationScope,
}

#[derive(Clone, Copy, Debug, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SkipAnnotationScope {
    #[default]
    Step,
    Line,
}

pub fn compile_hosts(opts: &Options) -> Result<Vec<String>> {
    let hosts = match &opts.trusted_hosts {
        None => DEFAULT_TRUSTED_HOSTS
            .iter()
            .map(|host| (*host).to_string())
            .collect(),
        Some(list) => list
            .iter()
            .enumerate()
            .map(|(index, host)| {
                url::configured_host(host).ok_or_else(|| {
                    let path = ConfigPath::default().key("options").key("trustedHosts").index(index);
                    let message = format!("invalid options for rule `{RULE_ID}` at {path}: trustedHosts entry `{host}` is not a host with an optional valid port");
                    OptionLocation::semantic(path, message)
                })
            })
            .collect::<Result<_>>()?,
    };
    for helper in &opts.download_helpers {
        if !valid_helper(helper) {
            anyhow::bail!(
                "{RULE_ID} options.downloadHelpers entry `{helper}` is not a command name"
            );
        }
    }
    Ok(hosts)
}

fn valid_helper(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

/// `Some(true)` is an action file. `Some(false)` is a workflow. `None` is ignored.
pub fn gha_kind(rel: &str) -> Option<bool> {
    let yaml = rel.ends_with(".yml") || rel.ends_with(".yaml");
    if !yaml {
        return None;
    }
    // GitHub only runs a workflow file directly under `.github/workflows/`.
    if let Some(name) = rel.strip_prefix(".github/workflows/") {
        if !name.is_empty() && !name.contains('/') {
            return Some(false);
        }
        return None;
    }
    if rel.starts_with(".github/actions/")
        && (rel.ends_with("/action.yml") || rel.ends_with("/action.yaml"))
    {
        return Some(true);
    }
    None
}

pub use runs::{check_shell, check_workflow, Policy};

#[cfg(test)]
mod coverage;
#[cfg(test)]
mod edges;
#[cfg(test)]
mod test_adapters;
#[cfg(test)]
mod tests;
