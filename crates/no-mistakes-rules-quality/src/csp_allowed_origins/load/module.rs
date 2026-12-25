//! The policies that a JS/TS module holds.
use super::super::extract::{is_static_csp_policy_string, HeaderKind};
use super::super::findings::{
    CollectedOrigins, DeferredPart, DeferredPolicy, DeferredPolicyArray, HeldPolicy, Sender,
};
use super::super::finite::combine_concat;
use super::super::{CspFacts, CspPolicySet};

/// A policy that the check cannot judge.
#[derive(Clone, Copy)]
pub(in crate::csp_allowed_origins) enum Unread {
    /// The value at this line is not static.
    Value(usize),
    /// The header that sends the value at this line is not known.
    Header(usize),
}

pub(super) fn read_module(
    origins: &CollectedOrigins,
    facts: &impl CspFacts,
) -> (CspPolicySet, Vec<Unread>) {
    let (mut strings, mut unread) = expand_policies(origins, facts);
    let mut has_report_only = origins.csp_report_only > 0;
    for held in &origins.held_policies {
        if let Sender::Pair { name, list } = &held.sender {
            let names = name.expand(facts);
            if *list == names.is_some_and(|names| HeaderKind::of(&names).is_some()) {
                continue;
            }
        }
        let (policies, values) = expand_policies(&held.collected, facts);
        match header_kind(held, facts) {
            Some(HeaderKind::ReportOnly) => {
                has_report_only |= !policies.is_empty();
                continue;
            }
            Some(HeaderKind::Enforced) => strings.extend(policies),
            None if !policies.is_empty() => unread.push(Unread::Header(held.line)),
            None => {}
        }
        unread.extend(values);
    }
    let mut parsed = CspPolicySet::parse_from_strings(&strings);
    if has_report_only {
        parsed.note_report_only();
    }
    (parsed, unread)
}

/// The kind of header that sends `held`, or `None` when that is not known.
fn header_kind(held: &HeldPolicy, facts: &impl CspFacts) -> Option<HeaderKind> {
    match &held.sender {
        Sender::ReportOnly => Some(HeaderKind::ReportOnly),
        Sender::Unknown => None,
        Sender::Pair { name, .. } => {
            let names = name.expand(facts).unwrap_or_default();
            Some(HeaderKind::of(&names).unwrap_or(HeaderKind::Enforced))
        }
        Sender::Named {
            name,
            is_header,
            report_only,
            other,
        } => {
            let names = name.expand(facts);
            let is_known = names.is_some() || !is_header;
            match HeaderKind::of(&names.unwrap_or_default()) {
                Some(HeaderKind::ReportOnly) => (!other).then_some(HeaderKind::ReportOnly),
                Some(HeaderKind::Enforced) => Some(HeaderKind::Enforced),
                // A policy beside a name that is no CSP header is judged like one
                // without a header.
                None => (is_known && !report_only).then_some(HeaderKind::Enforced),
            }
        }
    }
}

fn expand_policies(
    origins: &CollectedOrigins,
    facts: &impl CspFacts,
) -> (Vec<String>, Vec<Unread>) {
    let mut strings = origins.csp_strings.clone();
    let mut unanalyzable = origins.csp_unanalyzable.clone();
    for deferred in &origins.deferred_policies {
        match expand_deferred(deferred, facts) {
            Some(texts) => strings.extend(texts),
            None => unanalyzable.push(deferred.line),
        }
    }
    for arr in &origins.deferred_policy_arrays {
        expand_deferred_array(arr, facts, &mut strings, &mut unanalyzable);
    }
    let unread = unanalyzable.into_iter().map(Unread::Value).collect();
    (strings, unread)
}

fn expand_deferred(policy: &DeferredPolicy, facts: &impl CspFacts) -> Option<Vec<String>> {
    let acc = expand_parts(&policy.parts, facts)?;
    let any_policy = acc.iter().any(|text| is_static_csp_policy_string(text));
    let any_non_policy = acc.iter().any(|text| !is_static_csp_policy_string(text));
    if (policy.require_policy && (acc.is_empty() || any_non_policy))
        || (any_policy && any_non_policy)
    {
        return None;
    }
    Some(if any_policy { acc } else { Vec::new() })
}

fn expand_deferred_array(
    arr: &DeferredPolicyArray,
    facts: &impl CspFacts,
    strings: &mut Vec<String>,
    unanalyzable: &mut Vec<usize>,
) {
    let expanded: Vec<Option<Vec<String>>> = arr
        .deferred_elements
        .iter()
        .map(|parts| expand_parts(parts, facts))
        .collect();
    let any_policy = expanded
        .iter()
        .flatten()
        .flatten()
        .any(|text| is_static_csp_policy_string(text));
    if !any_policy {
        return;
    }
    if arr.has_unknown {
        unanalyzable.push(arr.line);
        return;
    }
    let mut collected = Vec::new();
    for item in expanded {
        let Some(texts) = item else {
            unanalyzable.push(arr.line);
            return;
        };
        if texts.is_empty() || texts.iter().any(|t| !is_static_csp_policy_string(t)) {
            unanalyzable.push(arr.line);
            return;
        }
        collected.extend(texts);
    }
    strings.extend(collected);
}

fn expand_parts(parts: &[DeferredPart], facts: &impl CspFacts) -> Option<Vec<String>> {
    let mut acc = vec![String::new()];
    for part in parts {
        let next = match part {
            DeferredPart::Text(text) => vec![text.clone()],
            DeferredPart::Finite { expr, nonce_slot } => match expr.expand(facts) {
                Some(values) => values,
                None if *nonce_slot => vec!["placeholder".to_owned()],
                None => return None,
            },
            DeferredPart::Origins {
                module,
                export_name,
                separator,
            } => {
                let strings = facts
                    .get(module)?
                    .origins
                    .const_string_exports
                    .get(export_name)?;
                vec![strings.join(separator)]
            }
        };
        acc = combine_concat(&acc, &next)?;
    }
    Some(acc)
}
