use super::{Input, RULE_ID};
use crate::codebase::ts_source::{DisableDirective, SourceStore};
use no_mistakes_metrics::duplication::CloneSpan;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::suppression::{
    SuppressedFinding, SuppressionDirective, SuppressionDirectiveKind,
};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default)]
pub(super) struct DirectiveRanges {
    ranges: Vec<(u32, u32)>,
    directives: Vec<SuppressionDirective>,
}

impl DirectiveRanges {
    pub(super) fn for_file(sources: &SourceStore, path: &Path) -> Self {
        let mut result = Self::default();
        let Some(comments) = sources.suppressions_for_path(path) else {
            return result;
        };
        if !comments.names_rule(RULE_ID) {
            return result;
        }
        for item in comments.audit_directives(None) {
            if item.misplaced.is_some() || *item.rule != *RULE_ID {
                continue;
            }
            let (line, kind, range) = match item.directive {
                DisableDirective::File { line } => {
                    return Self {
                        ranges: vec![(1, u32::MAX)],
                        directives: vec![SuppressionDirective {
                            kind: SuppressionDirectiveKind::File,
                            line: line as usize,
                        }],
                    };
                }
                DisableDirective::Line { line } => (line, SuppressionDirectiveKind::Line, line),
                DisableDirective::NextLine { line } => (
                    line,
                    SuppressionDirectiveKind::NextLine,
                    line.saturating_add(1),
                ),
            };
            result.ranges.push((range, range));
            result.directives.push(SuppressionDirective {
                kind,
                line: line as usize,
            });
        }
        result
    }

    pub(super) fn ranges(&self) -> &[(u32, u32)] {
        &self.ranges
    }

    pub(super) fn covers_file(&self) -> bool {
        self.ranges.as_slice() == [(1, u32::MAX)]
    }
    fn matching(&self, span: &CloneSpan) -> impl Iterator<Item = &SuppressionDirective> {
        let (start, end) = (span.start_line, span.end_line);
        self.ranges
            .iter()
            .zip(&self.directives)
            .filter_map(move |(&(first, last), directive)| {
                (start <= last && first <= end).then_some(directive)
            })
    }
}

pub(super) fn collect(
    inputs: &[Input<'_>],
    unfiltered: Vec<(RuleFinding, [CloneSpan; 2])>,
) -> Vec<SuppressedFinding> {
    let by_file = inputs
        .iter()
        .filter(|input| !input.suppressed.ranges().is_empty())
        .map(|input| (input.file.as_str(), &input.suppressed))
        .collect::<BTreeMap<_, _>>();
    if by_file.is_empty() {
        return Vec::new();
    }

    let mut suppressed = Vec::new();
    for (finding, spans) in unfiltered {
        for span in &spans {
            for directive in by_file
                .get(span.file.as_str())
                .into_iter()
                .flat_map(|ranges| ranges.matching(span))
            {
                suppressed.push(SuppressedFinding {
                    native_advisory: false,
                    domain: "filesystem".to_owned(),
                    rule: RULE_ID.to_owned(),
                    file: finding.file.clone(),
                    source_file: span.file.clone(),
                    line: Some(finding.line),
                    reason: finding.message.clone(),
                    directive: directive.clone(),
                });
            }
        }
    }
    suppressed.sort();
    suppressed.dedup();
    suppressed
}
