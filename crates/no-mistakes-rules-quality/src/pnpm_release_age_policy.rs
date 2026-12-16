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

    pub fn workspace_yaml(&self) -> &str {
        self.workspace_yaml
            .as_deref()
            .unwrap_or("pnpm-workspace.yaml")
    }

    pub fn dependabot_path(&self) -> &str {
        self.dependabot_path
            .as_deref()
            .unwrap_or(".github/dependabot.yml")
    }

    pub fn lockfile_path(&self) -> &str {
        self.lockfile_path.as_deref().unwrap_or("pnpm-lock.yaml")
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod policy_tests;
