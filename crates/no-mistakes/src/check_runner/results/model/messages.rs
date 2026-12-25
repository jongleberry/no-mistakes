use super::CheckResults;
use anyhow::Result;
use no_mistakes::codebase::rules::entry_messages::EntryMessages;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;

impl CheckResults {
    /// Runs last, so suppression and the baseline do not see text added here.
    /// Rules that call `with_message` themselves have already added it.
    pub fn apply_entry_messages(&mut self, root: &Path, config: &NoMistakesConfig) -> Result<()> {
        let messages = EntryMessages::new(root, config)?;
        if messages.is_empty() {
            return Ok(());
        }
        for finding in &mut self.rules {
            messages.apply(&finding.rule, &finding.file, &mut finding.message);
        }
        let unprefixed = &self.unprefixed_advisories;
        for finding in &mut self.advisories {
            let split = !unprefixed.is_empty()
                && unprefixed.contains(&(
                    finding.rule.clone(),
                    finding.file.clone(),
                    finding.line,
                    finding.message.clone(),
                ));
            if split {
                messages.apply_unprefixed(&finding.rule, &finding.file, &mut finding.message);
            } else {
                messages.apply(&finding.rule, &finding.file, &mut finding.message);
            }
        }
        for finding in &mut self.codebase {
            messages.apply(&finding.rule, &finding.file, &mut finding.message);
        }
        for finding in &mut self.integration {
            messages.apply_unprefixed(
                "integration-test-no-mocks",
                &finding.file,
                &mut finding.message,
            );
        }
        for finding in &mut self.suppressed {
            let split = finding.domain == "integration"
                || (finding.domain == "advisories"
                    && !unprefixed.is_empty()
                    && finding.line.is_some_and(|line| {
                        unprefixed.contains(&(
                            finding.rule.clone(),
                            finding.file.clone(),
                            line,
                            finding.reason.clone(),
                        ))
                    }));
            if split {
                messages.apply_unprefixed(&finding.rule, &finding.file, &mut finding.reason);
            } else {
                messages.apply(&finding.rule, &finding.file, &mut finding.reason);
            }
        }
        if let Some(report) = &mut self.baseline_ratchet {
            let sites = report.new.iter_mut().chain(&mut report.baselined);
            for site in sites.chain(&mut report.exempted) {
                let file = site.diagnostic_file.as_ref().unwrap_or(&site.file);
                if let (Some(rule), Some(text)) =
                    (site.kind.strip_prefix("advisory:"), &mut site.message)
                {
                    let split = !unprefixed.is_empty()
                        && site.line.is_some_and(|line| {
                            unprefixed.contains(&(
                                rule.to_owned(),
                                file.clone(),
                                line,
                                text.clone(),
                            ))
                        });
                    if split {
                        messages.apply_unprefixed(rule, file, text);
                    } else {
                        messages.apply(rule, file, text);
                    }
                }
            }
        }
        Ok(())
    }
}
