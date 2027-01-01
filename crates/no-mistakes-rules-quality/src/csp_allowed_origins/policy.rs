use std::collections::BTreeMap;
use std::path::Path;

mod documents;
mod origin;
mod source;
mod structured;
mod text;
mod value;

use super::extract::is_static_csp_policy_string;
pub(crate) use origin::CspDirective;
pub use origin::ParsedOrigin;
use source::{parse_source_token, source_matches, CspSource};

#[derive(Default)]
pub(crate) struct CspPolicy {
    directives: BTreeMap<CspDirective, Vec<CspSource>>,
}

#[derive(Default)]
pub(crate) struct CspPolicySet {
    policies: Vec<CspPolicy>,
    /// A `Content-Security-Policy-Report-Only` policy was left out.
    left_out_report_only: bool,
    pub(super) unread_value: bool,
}

impl CspPolicySet {
    pub(crate) fn is_empty(&self) -> bool {
        self.policies.is_empty()
    }

    pub(crate) fn left_out_report_only(&self) -> bool {
        self.left_out_report_only
    }

    pub(crate) fn note_report_only(&mut self) {
        self.left_out_report_only = true;
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.policies.extend(other.policies);
        self.unread_value |= other.unread_value;
        self.left_out_report_only |= other.left_out_report_only;
    }

    /// Adds the policies of one header, which the browser enforces unless the
    /// header is `report_only`.
    fn add(&mut self, policies: Vec<CspPolicy>, report_only: bool) {
        if report_only {
            self.left_out_report_only |= !policies.is_empty();
        } else {
            self.policies.extend(policies);
        }
    }

    pub(crate) fn parse_from_strings(strings: &[String]) -> Self {
        let mut policies = Vec::new();
        for text in strings {
            policies.extend(CspPolicy::parse_list(text));
        }
        Self {
            policies,
            ..Self::default()
        }
    }

    pub(crate) fn parse_file(path: &Path, text: &str) -> Self {
        structured::parse_policies(path, text).unwrap_or_else(|| Self::parse_from_text(text))
    }

    pub(crate) fn parse_from_text(text: &str) -> Self {
        text::parse_policies_from_text(text)
    }

    pub(crate) fn allows(
        &self,
        directive: CspDirective,
        origin: &ParsedOrigin,
        self_origins: &[ParsedOrigin],
    ) -> bool {
        !self.policies.is_empty()
            && self
                .policies
                .iter()
                .all(|policy| policy.allows(directive, origin, self_origins))
    }
}

impl CspPolicy {
    pub(super) fn is_empty(&self) -> bool {
        self.directives.is_empty()
    }

    /// The policies of a header value, separated by commas.
    pub(super) fn parse_list(text: &str) -> Vec<Self> {
        text.split(',').filter_map(Self::parse).collect()
    }

    /// The policies of a string without a header name. A directive name without
    /// a source, such as an item of a list of names, is not a policy there.
    pub(super) fn parse_unnamed(text: &str) -> Vec<Self> {
        text.split(',')
            .filter(|serialized| is_static_csp_policy_string(serialized))
            .filter_map(Self::parse)
            .collect()
    }

    fn parse(serialized: &str) -> Option<Self> {
        let mut policy = Self::default();
        policy.parse_single_policy(serialized);
        (!policy.is_empty()).then_some(policy)
    }

    pub(super) fn parse_single_policy(&mut self, text: &str) {
        for part in text.split(';') {
            let mut tokens = part.split_whitespace();
            let Some(name) = tokens.next() else {
                continue;
            };
            let Some(directive) = CspDirective::parse(name) else {
                continue;
            };
            let sources: Vec<CspSource> = tokens.filter_map(parse_source_token).collect();
            self.directives.entry(directive).or_insert(sources);
        }
    }

    fn allows(
        &self,
        directive: CspDirective,
        origin: &ParsedOrigin,
        self_origins: &[ParsedOrigin],
    ) -> bool {
        let Some(sources) = self.effective_sources(directive) else {
            return true;
        };
        sources
            .iter()
            .any(|source| source_matches(source, origin, self_origins))
    }

    fn effective_sources(&self, directive: CspDirective) -> Option<&[CspSource]> {
        match directive {
            CspDirective::Script => self
                .directives
                .get(&CspDirective::ScriptElem)
                .or_else(|| self.directives.get(&CspDirective::Script)),
            CspDirective::Style => self
                .directives
                .get(&CspDirective::StyleElem)
                .or_else(|| self.directives.get(&CspDirective::Style)),
            CspDirective::Frame => self
                .directives
                .get(&CspDirective::Frame)
                .or_else(|| self.directives.get(&CspDirective::Child)),
            other => self.directives.get(&other),
        }
        .or_else(|| self.directives.get(&CspDirective::Default))
        .map(Vec::as_slice)
    }
}

#[cfg(test)]
mod header_forms_tests;
#[cfg(test)]
mod tests;
