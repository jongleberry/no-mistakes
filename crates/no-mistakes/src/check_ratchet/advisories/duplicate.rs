use crate::check_ratchet::BaselineSite;
use crate::codebase::rules::test_no_duplicate_bodies::{baseline::Identity, RULE_ID};
use crate::codebase::ts_source::SourceStore;

pub(super) fn duplicate_identity(
    sources: &SourceStore,
    rule: &str,
    file: &str,
    line: usize,
    message: &str,
) -> Option<Identity> {
    (rule == RULE_ID)
        .then(|| sources.duplicate_body_identities.get(file, line, message))
        .flatten()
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
