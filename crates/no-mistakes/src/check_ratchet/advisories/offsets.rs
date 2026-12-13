use super::{fingerprint, CheckFactMap, NoMistakesConfig, Path, RuleFinding, SqlFingerprints};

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
            let (recorded, statement) = if index(finding).is_some() {
                let recorded = facts.baseline_sql_gaps.as_ref().and_then(|sink| {
                    let target = finding.target.clone()?;
                    let texts = sink
                        .offsets
                        .get(&(finding.file.clone(), finding.line, target))?;
                    Some(fingerprint(texts.iter()))
                });
                let statement = recorded.clone().or_else(|| {
                    locate(
                        &crate::config::resolve(root, Path::new(&finding.file)),
                        facts,
                        finding.line,
                        None,
                    )
                });
                (recorded.is_some(), statement)
            } else {
                (false, None)
            };
            if let Some(statement) = statement {
                let mut legacy = vec![super::legacy::statement_fingerprint(
                    &statement,
                    &finding.file,
                    Some(finding.line),
                    &finding.message,
                )];
                if recorded {
                    if let Some(line_stmt) = locate(
                        &crate::config::resolve(root, Path::new(&finding.file)),
                        facts,
                        finding.line,
                        None,
                    ) {
                        if line_stmt != statement {
                            legacy.push(super::legacy::statement_fingerprint(
                                &line_stmt,
                                &finding.file,
                                Some(finding.line),
                                &finding.message,
                            ));
                        }
                    }
                }
                saved.remember_digest(finding, Some((fingerprint([statement.as_str()]), legacy)));
            }
        }
        saved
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
