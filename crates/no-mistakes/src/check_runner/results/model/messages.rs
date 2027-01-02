use super::CheckResults;
use anyhow::Result;
use no_mistakes::codebase::rules::entry_messages::EntryMessages;
use no_mistakes::config::v2::NoMistakesConfig;
use std::collections::BTreeSet;
use std::path::Path;

type UnprefixedAdvisories = BTreeSet<(String, String, usize, String)>;

fn apply_advisory(
    messages: &EntryMessages<'_>,
    unprefixed: &UnprefixedAdvisories,
    rule: &str,
    file: &str,
    line: Option<usize>,
    text: &mut String,
) {
    let split = !unprefixed.is_empty()
        && line.is_some_and(|line| {
            unprefixed.contains(&(rule.to_owned(), file.to_owned(), line, text.clone()))
        });
    if split {
        messages.apply_unprefixed(rule, file, text);
    } else {
        messages.apply(rule, file, text);
    }
}

fn apply_suppressed(
    messages: &EntryMessages<'_>,
    unprefixed: &UnprefixedAdvisories,
    origins: &super::super::suppression::Origins,
    suppressed: &mut [no_mistakes::codebase::rules::SuppressedFinding],
) {
    for finding in suppressed {
        let rule = origins.rule(finding).unwrap_or(&finding.rule);
        if finding.domain == "integration" {
            messages.apply_unprefixed(rule, &finding.file, &mut finding.reason);
        } else if finding.domain == "advisories" {
            apply_advisory(
                messages,
                unprefixed,
                rule,
                &finding.file,
                finding.line,
                &mut finding.reason,
            );
        } else {
            messages.apply(rule, &finding.file, &mut finding.reason);
        }
    }
}

fn apply_baseline_ratchet(
    messages: &EntryMessages<'_>,
    unprefixed: &UnprefixedAdvisories,
    report: &mut no_mistakes::check_ratchet::BaselineReport,
) {
    let sites = report.new.iter_mut().chain(&mut report.baselined);
    for site in sites.chain(&mut report.exempted) {
        let file = site.diagnostic_file.as_ref().unwrap_or(&site.file);
        if let (Some(rule), Some(text)) = (site.kind.strip_prefix("advisory:"), &mut site.message) {
            apply_advisory(messages, unprefixed, rule, file, site.line, text);
        }
    }
}

impl CheckResults {
    /// Runs last, so suppression and the baseline do not see text added here.
    /// Rules that call `with_message` themselves have already added it.
    pub fn apply_entry_messages(&mut self, root: &Path, config: &NoMistakesConfig) -> Result<()> {
        let messages = EntryMessages::new(root, config)?;
        if !messages.is_empty() {
            self.apply_custom_messages(&messages);
        }
        // Both baseline fingerprints and custom advisory routing use the original message.
        self.group_queries(config);
        self.apply_template_hints();
        Ok(())
    }

    fn apply_template_hints(&mut self) {
        if self.template_hints.is_empty() {
            return;
        }
        for (findings, groups) in [
            (&mut self.rules, &self.query_gaps.blocking),
            (&mut self.advisories, &self.query_gaps.advising),
        ] {
            for (index, finding) in findings.iter_mut().enumerate() {
                let marker = if finding.file.ends_with(".py") {
                    "#"
                } else {
                    "//"
                };
                let rules = groups.get(index).map_or_else(
                    || std::slice::from_ref(&finding.rule),
                    |group| group.affected_rules.as_slice(),
                );
                for rule in rules {
                    if self.template_hints.contains(&(
                        finding.file.clone(),
                        rule.clone(),
                        finding.line,
                    )) {
                        let prefix = if finding.message.ends_with('.') {
                            " "
                        } else {
                            ". "
                        };
                        finding.message.push_str(&format!(
                            "{prefix}Trailing -- no-mistakes-disable-line is ignored in embedded SQL. \
                             Put a comment on its own line directly above the reported line. \
                             Inside the SQL string, use -- no-mistakes-disable-next-line {rule}. \
                             In host code, including above an opening quote, use {marker} no-mistakes-disable-next-line {rule}."
                        ));
                    }
                }
            }
        }
    }

    fn apply_custom_messages(&mut self, messages: &EntryMessages<'_>) {
        for finding in &mut self.rules {
            messages.apply(&finding.rule, &finding.file, &mut finding.message);
        }
        let unprefixed = &self.unprefixed_advisories;
        for finding in &mut self.advisories {
            apply_advisory(
                messages,
                unprefixed,
                &finding.rule,
                &finding.file,
                Some(finding.line),
                &mut finding.message,
            );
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
        apply_suppressed(messages, unprefixed, &self.origins, &mut self.suppressed);
        if let Some(report) = &mut self.baseline_ratchet {
            apply_baseline_ratchet(messages, unprefixed, report);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
