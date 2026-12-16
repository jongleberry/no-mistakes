use super::{rendering, NextjsCachingFinding, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_rule_kernel::config::analysis_policy::{EffectiveRuleAnalysis, Effort};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;

pub struct CachingFacts<'a> {
    pub source: Option<&'a str>,
    pub parse_error: bool,
    pub low: Option<&'a [NextjsCachingFinding]>,
    pub max: Option<&'a [NextjsCachingFinding]>,
}

impl CachingFacts<'_> {
    pub fn append(
        self,
        diagnostics: &mut AnalysisDiagnostics,
        root: &Path,
        path: &Path,
        in_scope: impl FnOnce() -> bool,
        policy: EffectiveRuleAnalysis,
        defer_suppression: bool,
    ) -> Result<()> {
        let selected = match policy.effort {
            Effort::Low => self.low,
            Effort::Max => self.max,
        };
        // Only complete empty projections can bypass scope and error handling.
        if self.source.is_some() && selected.is_some_and(<[_]>::is_empty) {
            return Ok(());
        }
        if !in_scope() || self.parse_error {
            return Ok(());
        }
        let Some(source) = self.source else {
            bail!("{} requires source facts for {}", RULE_ID, path.display());
        };
        let Some(cache_facts) = selected else {
            bail!(
                "{} requires Next.js caching facts for {}",
                RULE_ID,
                path.display()
            );
        };
        rendering::append_diagnostics(
            diagnostics,
            root,
            path,
            source,
            cache_facts,
            policy,
            defer_suppression,
        );
        Ok(())
    }
}
