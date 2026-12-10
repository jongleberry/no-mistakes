use super::groups::Member;
use crate::check_ratchet::fingerprint;
use crate::codebase::ts_source::SourceStore;
use dashmap::DashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

pub(crate) struct ProjectLocation {
    pub(super) display: String,
    pub(crate) key: String,
    pub(crate) root: PathBuf,
}

#[derive(Clone)]
pub(crate) struct Identity {
    pub(crate) project: Option<Arc<ProjectLocation>>,
    pub(crate) fingerprint: String,
}

type FindingKey = (String, usize, String);

#[derive(Default)]
pub(crate) struct Identities(OnceLock<DashMap<FindingKey, Identity>>);

impl Identities {
    pub(crate) fn get(&self, file: &str, line: usize, message: &str) -> Option<Identity> {
        self.0
            .get()?
            .get(&(file.into(), line, message.into()))
            .map(|entry| entry.value().clone())
    }
}

pub(super) fn remember(
    sources: &SourceStore,
    finding: &RuleFinding,
    kind: &str,
    anchor: &Member<'_>,
    group: &[&Member<'_>],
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
                no_mistakes_rule_kernel::check_ratchet::fingerprint_bytes([
                    segment.tokens.as_slice(),
                    &nodes,
                ])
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
    sources
        .duplicate_body_identities
        .0
        .get_or_init(DashMap::new)
        .entry((finding.file.clone(), finding.line, finding.message.clone()))
        .or_insert(identity);
}
