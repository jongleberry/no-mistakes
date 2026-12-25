use super::CheckResults;
use anyhow::Result;
use no_mistakes::codebase::rules::entry_messages::EntryMessages;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;

impl CheckResults {
    /// Runs last: suppression and the baseline compare the generated text.
    pub fn apply_entry_messages(&mut self, root: &Path, config: &NoMistakesConfig) -> Result<()> {
        let messages = EntryMessages::new(root, config)?;
        if messages.is_empty() {
            return Ok(());
        }
        for finding in self.rules.iter_mut().chain(&mut self.advisories) {
            messages.apply(&finding.rule, &finding.file, &mut finding.message);
        }
        for finding in &mut self.codebase {
            messages.apply(&finding.rule, &finding.file, &mut finding.message);
        }
        for finding in &mut self.integration {
            let rule = "integration-test-no-mocks";
            messages.apply(rule, &finding.file, &mut finding.message);
        }
        for finding in &mut self.suppressed {
            messages.apply(&finding.rule, &finding.file, &mut finding.reason);
        }
        if let Some(report) = &mut self.baseline_ratchet {
            let sites = report.new.iter_mut().chain(&mut report.baselined);
            for site in sites.chain(&mut report.exempted) {
                let file = site.diagnostic_file.as_ref().unwrap_or(&site.file);
                if let (Some(rule), Some(text)) =
                    (site.kind.strip_prefix("advisory:"), &mut site.message)
                {
                    messages.apply(rule, file, text);
                }
            }
        }
        Ok(())
    }
}
