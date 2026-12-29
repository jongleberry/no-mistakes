use super::{AnalysisOptions, Path, Result, RuleSelection};

impl AnalysisOptions {
    pub(crate) fn selection(
        &self,
        root: &Path,
        config: Option<&Path>,
        tsconfig: Option<&Path>,
    ) -> Result<RuleSelection> {
        anyhow::ensure!(
            self.files.is_none() || self.connection_env.is_none(),
            "a live catalog requires a full check"
        );
        RuleSelection::parse(&self.only, &self.skip)?.with_files(
            root,
            self.files.as_deref(),
            config,
            tsconfig,
        )
    }
}

impl AnalysisOptions {
    pub(crate) fn baseline_mode(
        &self,
        mode: no_mistakes::check_ratchet::BaselineWriteMode,
    ) -> Result<no_mistakes::check_ratchet::BaselineWriteMode> {
        use no_mistakes::check_ratchet::BaselineWriteMode;
        let Some(id) = &self.transfer else {
            return Ok(mode);
        };
        anyhow::ensure!(
            mode == BaselineWriteMode::Write && self.only.is_empty() && self.skip.is_empty(),
            "transfer requires a full baseline write without allowGrowth"
        );
        let token = u128::from_str_radix(id, 16)
            .ok()
            .filter(|v| format!("{v:032x}") == *id);
        Ok(BaselineWriteMode::Transfer(token.ok_or_else(|| {
            anyhow::anyhow!("use the transfer ID printed by check")
        })?))
    }
}
