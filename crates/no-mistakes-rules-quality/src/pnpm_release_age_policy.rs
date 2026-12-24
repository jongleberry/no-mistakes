use serde::Deserialize;
mod lockfile;
pub mod policy;
pub const RULE_ID: &str = "pnpm-release-age-policy";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub permanent_packages: Vec<PermanentPackage>,
    pub temporary_selectors: Vec<String>,
    pub temporary_groups: Vec<TemporaryGroup>,
    pub scoped_prefixes: Vec<String>,
    pub workspace_yaml: Option<String>,
    pub bunfig_path: Option<String>,
    pub dependabot_path: Option<String>,
    pub lockfile_path: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct PermanentPackage {
    pub name: String,
    pub pattern: Option<String>,
    pub reason: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct TemporaryGroup {
    pub selectors: Vec<String>,
    pub reason: String,
    pub eligible_for_removal_at: String,
}

impl Options {
    pub fn configured(&self) -> bool {
        !self.permanent_packages.is_empty()
            || !self.temporary_selectors.is_empty()
            || !self.temporary_groups.is_empty()
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        if self.workspace_yaml.is_some() && self.bunfig_path.is_some() {
            anyhow::bail!(
                "{RULE_ID}: options.workspaceYaml and options.bunfigPath cannot both be set"
            );
        }
        Ok(())
    }

    pub fn workspace_yaml(&self) -> &str {
        self.workspace_yaml
            .as_deref()
            .unwrap_or("pnpm-workspace.yaml")
    }

    pub fn bunfig_path(&self) -> Option<&str> {
        self.bunfig_path.as_deref()
    }

    pub fn source_path(&self) -> &str {
        self.bunfig_path
            .as_deref()
            .unwrap_or_else(|| self.workspace_yaml())
    }

    pub fn exclude_key(&self) -> &'static str {
        if self.bunfig_path.is_some() {
            "minimumReleaseAgeExcludes"
        } else {
            "minimumReleaseAgeExclude"
        }
    }

    /// The configured Dependabot file, or the first of GitHub's two names that
    /// `exists`.
    pub fn dependabot_path(&self, exists: impl Fn(&str) -> bool) -> &str {
        const NAMES: [&str; 2] = [".github/dependabot.yml", ".github/dependabot.yaml"];
        let default = NAMES
            .into_iter()
            .find(|name| exists(name))
            .unwrap_or(NAMES[0]);
        self.dependabot_path.as_deref().unwrap_or(default)
    }

    pub fn lockfile_path(&self) -> &str {
        self.lockfile_path
            .as_deref()
            .unwrap_or(if self.bunfig_path.is_some() {
                "bun.lock"
            } else {
                "pnpm-lock.yaml"
            })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod policy_tests;
