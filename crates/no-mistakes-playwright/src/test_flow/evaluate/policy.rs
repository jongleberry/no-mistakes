use crate::test_flow::Statement;
use regex::Regex;
use regex_syntax::hir::{literal, Look};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct DisallowedTargetPattern {
    pub source: String,
    pub regex: Regex,
    no_looks: bool,
    start_only: bool,
    end_only: bool,
    required_prefixes: Option<Vec<Vec<u8>>>,
    required_suffixes: Option<Vec<Vec<u8>>>,
}

impl DisallowedTargetPattern {
    pub fn compile(source: String, regex: Regex) -> Self {
        let (no_looks, start_only, end_only, required_prefixes, required_suffixes) =
            match regex_syntax::Parser::new().parse(&source) {
                Ok(hir) => {
                    let props = hir.properties();
                    let looks = props.look_set();
                    let no_looks = looks.is_empty();
                    let start_only = !no_looks
                        && looks
                            .iter()
                            .all(|l| matches!(l, Look::Start | Look::StartLF | Look::StartCRLF));
                    let end_only = !no_looks
                        && looks
                            .iter()
                            .all(|l| matches!(l, Look::End | Look::EndLF | Look::EndCRLF));
                    let pl = props.look_set_prefix();
                    let sl = props.look_set_suffix();
                    let required_prefixes = (pl.contains(Look::Start)
                        || pl.contains(Look::StartLF))
                    .then(|| extract_literals(&hir, literal::ExtractKind::Prefix))
                    .flatten();
                    let required_suffixes = (sl.contains(Look::End) || sl.contains(Look::EndLF))
                        .then(|| extract_literals(&hir, literal::ExtractKind::Suffix))
                        .flatten();
                    (
                        no_looks,
                        start_only,
                        end_only,
                        required_prefixes,
                        required_suffixes,
                    )
                }
                Err(_) => (false, false, false, None, None),
            };
        Self {
            source,
            regex,
            no_looks,
            start_only,
            end_only,
            required_prefixes,
            required_suffixes,
        }
    }

    fn match_template(&self, segments: &[TemplateSegment]) -> TargetVerdict {
        if self.no_looks
            && segments
                .iter()
                .any(|seg| matches!(seg, TemplateSegment::Known(s) if self.regex.is_match(s)))
        {
            return TargetVerdict::ProvenMatch;
        }
        if self.start_only
            && matches!(segments.first(), Some(TemplateSegment::Known(s)) if self.regex.is_match(s))
        {
            return TargetVerdict::ProvenMatch;
        }
        if self.end_only
            && matches!(segments.last(), Some(TemplateSegment::Known(s)) if self.regex.is_match(s))
        {
            return TargetVerdict::ProvenMatch;
        }
        if let (Some(prefixes), Some(TemplateSegment::Known(first))) =
            (&self.required_prefixes, segments.first())
        {
            let fb = first.as_bytes();
            if prefixes
                .iter()
                .all(|p| !fb.starts_with(p) && !p.starts_with(fb))
            {
                return TargetVerdict::ProvenClean;
            }
        }
        if let (Some(suffixes), Some(TemplateSegment::Known(last))) =
            (&self.required_suffixes, segments.last())
        {
            let lb = last.as_bytes();
            if suffixes
                .iter()
                .all(|s| !lb.ends_with(s) && !s.ends_with(lb))
            {
                return TargetVerdict::ProvenClean;
            }
        }
        TargetVerdict::Incomplete
    }
}

fn extract_literals(
    hir: &regex_syntax::hir::Hir,
    kind: literal::ExtractKind,
) -> Option<Vec<Vec<u8>>> {
    let seq = literal::Extractor::new().kind(kind).extract(hir);
    let literals = seq.literals()?;
    (!literals.is_empty()).then(|| literals.iter().map(|lit| lit.as_bytes().to_vec()).collect())
}

#[derive(Clone, Debug, Default)]
pub struct FlowPolicy {
    pub max_navigations_per_test: Option<usize>,
    pub disallowed_navigation_targets: Vec<DisallowedTargetPattern>,
}

impl FlowPolicy {
    pub fn is_default(&self) -> bool {
        self.max_navigations_per_test.is_none() && self.disallowed_navigation_targets.is_empty()
    }

    pub fn merge_from(&mut self, other: &Self) {
        self.max_navigations_per_test = match (
            self.max_navigations_per_test,
            other.max_navigations_per_test,
        ) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
        for pattern in &other.disallowed_navigation_targets {
            if !self
                .disallowed_navigation_targets
                .iter()
                .any(|existing| existing.source == pattern.source)
            {
                self.disallowed_navigation_targets.push(pattern.clone());
            }
        }
    }

    pub(super) fn match_exact(&self, target: &str) -> Option<&str> {
        self.disallowed_navigation_targets
            .iter()
            .find(|pattern| pattern.regex.is_match(target))
            .map(|pattern| pattern.source.as_str())
    }

    pub(super) fn match_template(&self, segments: &[TemplateSegment]) -> TemplateMatch<'_> {
        let mut any_incomplete = false;
        for pattern in &self.disallowed_navigation_targets {
            match pattern.match_template(segments) {
                TargetVerdict::ProvenMatch => return TemplateMatch::Disallowed(&pattern.source),
                TargetVerdict::ProvenClean => {}
                TargetVerdict::Incomplete => any_incomplete = true,
            }
        }
        if any_incomplete {
            TemplateMatch::Incomplete
        } else {
            TemplateMatch::Clean
        }
    }
}

#[derive(Clone)]
pub(super) enum TemplateSegment {
    Known(Arc<str>),
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetVerdict {
    ProvenMatch,
    ProvenClean,
    Incomplete,
}

pub(super) enum TemplateMatch<'a> {
    Disallowed(&'a str),
    Clean,
    Incomplete,
}

pub(super) fn contains_control_flow(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| {
        matches!(
            statement,
            Statement::If { .. }
                | Statement::Loop { .. }
                | Statement::Switch { .. }
                | Statement::Try { .. }
                | Statement::Throw(..)
        )
    })
}
