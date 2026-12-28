use super::groups::Member;
use no_mistakes_rule_kernel::check_ratchet::{fingerprint, fingerprint_bytes};
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::test_no_duplicate_bodies::baseline::{
    Identities, Identity, ProjectLocation,
};

pub(super) fn remember(
    identities: &Identities,
    finding: &RuleFinding,
    kind: &str,
    anchor: &Member<'_>,
    group: &[Member<'_>],
) {
    let mut members: Vec<_> = group
        .iter()
        .map(|member| {
            let file = member
                .location
                .as_ref()
                .map_or(member.file.as_ref(), |project| project.key.as_str());
            let body = member.body;
            let shape = if body.expression {
                "expression"
            } else {
                "block"
            };
            let syntax = body.segments.iter().map(|segment| {
                let nodes: Vec<_> = segment
                    .syntax
                    .iter()
                    .flat_map(|node| node.to_le_bytes())
                    .collect();
                fingerprint_bytes([segment.tokens.as_slice(), &nodes])
            });
            fingerprint(
                [file, body.title.as_deref().unwrap_or_default(), shape]
                    .into_iter()
                    .chain(syntax.collect::<Vec<_>>().iter().map(String::as_str)),
            )
        })
        .collect();
    members.sort_unstable();
    let identity = Identity {
        project: anchor.location.clone(),
        fingerprint: fingerprint(std::iter::once(kind).chain(members.iter().map(String::as_str))),
    };
    identities.insert(
        (finding.file.clone(), finding.line, finding.message.clone()),
        identity,
    );
}
