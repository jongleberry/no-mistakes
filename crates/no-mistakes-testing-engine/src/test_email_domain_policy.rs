//! Shared options and validation for `test-email-domain-policy`.

use crate::ids::TEST_EMAIL_DOMAIN_POLICY as RULE_ID;
use anyhow::{Context, Result};
use regex::Regex;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub banned_domains: Option<Vec<String>>,
    #[serde(default)]
    pub allowed_email_patterns: Vec<String>,
    #[serde(default)]
    pub replacement: Option<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.banned_domains.is_some(),
            "{RULE_ID}: bannedDomains is required; list the domains to ban, or `[]` for none"
        );
        for pattern in &self.allowed_email_patterns {
            Regex::new(pattern).with_context(|| {
                format!("{RULE_ID} contains invalid allowed pattern `{pattern}`")
            })?;
        }
        Ok(())
    }
}
