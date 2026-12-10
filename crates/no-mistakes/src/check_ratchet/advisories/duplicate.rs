use crate::check_ratchet::BaselineSite;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::test_no_duplicate_bodies::{baseline::Identity, RULE_ID};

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
        exemption,
        message: Some(message.into()),
        analysis_profiles: Default::default(),
    }
}
