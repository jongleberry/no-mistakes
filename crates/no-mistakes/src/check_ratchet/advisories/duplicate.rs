use crate::check_ratchet::BaselineSite;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::test_no_duplicate_bodies::project_paths::{ExternalPath, ProjectPaths};
use crate::codebase::rules::test_no_duplicate_bodies::{baseline::Identity, RULE_ID};
use crate::codebase::rules::RuleFinding;

fn is_directive_audit(finding: &RuleFinding) -> bool {
    matches!(
        finding.rule.as_str(),
        "invalid-disable-directive" | "unused-disable-directive"
    )
}

pub(super) fn directive_line_rule(finding: &RuleFinding) -> &str {
    if is_directive_audit(finding) && finding.target.as_deref() == Some(RULE_ID) {
        RULE_ID
    } else {
        &finding.rule
    }
}

pub(super) fn external_directive<'a>(
    projects: &'a ProjectPaths,
    finding: &'a RuleFinding,
) -> Option<ExternalPath<'a>> {
    is_directive_audit(finding)
        .then(|| projects.external_displayed(&finding.file))
        .flatten()
}

pub(super) fn duplicate_identity(
    facts: &CheckFactMap,
    rule: &str,
    file: &str,
    line: usize,
    message: &str,
) -> Option<Identity> {
    if rule != RULE_ID {
        return None;
    }
    facts
        .duplicate_body_identities
        .as_deref()?
        .get(file, line, message)
}

pub(super) fn duplicate_site(
    identity: Identity,
    file: String,
    line: usize,
    message: &str,
    exemption: Option<String>,
) -> BaselineSite {
    let (file, diagnostic_file) = match identity.project {
        Some(project) => (project.key.clone(), Some(file)),
        None => (file, None),
    };
    BaselineSite {
        kind: format!("advisory:{RULE_ID}"),
        file,
        diagnostic_file,
        line: Some(line),
        fingerprint: identity.fingerprint,
        legacy_fingerprints: Vec::new(),
        exemption,
        message: Some(message.into()),
        analysis_profiles: Default::default(),
    }
}
