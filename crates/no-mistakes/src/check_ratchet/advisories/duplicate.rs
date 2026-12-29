use crate::check_ratchet::BaselineSite;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::test_no_duplicate_bodies::project_paths::{ExternalPath, ProjectPaths};
use crate::codebase::rules::test_no_duplicate_bodies::{baseline::Identity, RULE_ID};
use crate::codebase::rules::RuleFinding;

fn is_directive_audit(rule: &str) -> bool {
    matches!(
        rule,
        "invalid-disable-directive" | "unused-disable-directive"
    )
}

pub(super) fn directive_line_rule(finding: &RuleFinding) -> &str {
    if is_directive_audit(&finding.rule) && finding.target.as_deref() == Some(RULE_ID) {
        RULE_ID
    } else {
        &finding.rule
    }
}

/// The project file of a finding outside the root, whose absolute path a
/// baseline cannot store. Repeated bodies carry theirs in their identity.
pub(super) fn external_file<'a>(
    projects: &'a ProjectPaths,
    rule: &str,
    file: &'a str,
) -> Option<ExternalPath<'a>> {
    (rule == RULE_ID || is_directive_audit(rule))
        .then(|| projects.external_displayed(file))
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
        complexity_symbol: None,
        diagnostic_file,
        line: Some(line),
        fingerprint: identity.fingerprint,
        legacy_fingerprints: Vec::new(),
        exemption,
        message: Some(message.into()),
        analysis_profiles: Default::default(),
    }
}
