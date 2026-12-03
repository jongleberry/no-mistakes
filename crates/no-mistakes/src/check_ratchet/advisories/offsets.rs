use super::{
    detail, fingerprint, without_helper_lines, CheckFactMap, NoMistakesConfig, Path, RuleFinding,
    SqlFingerprints,
};

impl SqlFingerprints {
    #[doc(hidden)]
    pub fn for_rule_findings<'a>(
        root: &Path,
        facts: &CheckFactMap,
        config: &NoMistakesConfig,
        findings: impl IntoIterator<Item = &'a RuleFinding>,
    ) -> Self {
        let mut saved = Self::default();
        if config.baseline_ratchet.is_none() {
            return saved;
        }
        let locate = crate::codebase::postgres_analysis::hooks().ratchet_sql_line_digest;
        for finding in findings {
            if !config.rule_is_advisory(&finding.rule) {
                continue;
            }
            let statement = if let Some(offset) = index(finding) {
                let embedded = facts.baseline_sql_gaps.as_ref().and_then(|sink| {
                    let target = finding.target.clone()?;
                    let texts = sink
                        .offsets
                        .get(&(finding.file.clone(), finding.line, target))?;
                    Some(fingerprint(texts.iter()))
                });
                embedded.or_else(|| {
                    locate(
                        &root.join(&finding.file),
                        facts,
                        finding.line,
                        None,
                        Some(offset),
                    )
                })
            } else {
                native_finding_digest(facts, finding)
            };
            if let Some(statement) = statement {
                let detail = without_helper_lines(detail(
                    &finding.file,
                    Some(finding.line),
                    &finding.message,
                ));
                saved.remember_digest(
                    finding,
                    Some(fingerprint([statement.as_str(), detail.as_ref()])),
                );
            }
        }
        saved
    }
}

fn native_finding_digest(facts: &CheckFactMap, finding: &RuleFinding) -> Option<String> {
    let sink = facts.baseline_sql_gaps.as_ref()?;
    let digests = sink.native_findings.get(&(
        finding.rule.clone(),
        finding.file.clone(),
        finding.line,
        finding.message.clone(),
    ))?;
    if digests.len() == 1 {
        digests.first().cloned()
    } else {
        Some(fingerprint(digests.iter()))
    }
}

pub(in crate::check_ratchet) fn index(finding: &RuleFinding) -> Option<usize> {
    if finding.rule != "postgres-no-offset" {
        return None;
    }
    match finding.target.as_deref()? {
        "offset" => Some(0),
        target => target
            .strip_prefix("offset#")
            .and_then(|ordinal| ordinal.parse::<usize>().ok())?
            .checked_sub(1),
    }
}
