use super::SourceToken;
use cpd_core::detect::{detect_prepared, PathFilters, PreparedSource};
use cpd_core::models::Fragment;
use serde::Serialize;
use std::collections::BTreeMap;

mod gaps;
mod overlap;

pub struct DuplicationSource<'a> {
    pub file: &'a str,
    pub tokens: &'a [SourceToken],
    pub suppressed: &'a [(u32, u32)],
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloneSpan {
    pub file: String,
    pub start_line: u32,
    pub end_line: u32,
    pub matched_lines: u32,
    #[serde(skip)]
    pub start_offset: u32,
    #[serde(skip)]
    pub end_offset: u32,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloneMatch {
    pub first: CloneSpan,
    pub second: CloneSpan,
    pub token_count: u32,
    pub similarity: f32,
}

pub fn detect(
    sources: &[DuplicationSource<'_>],
    min_tokens: usize,
    max_gap_lines: usize,
) -> Vec<CloneMatch> {
    detect_selected(sources, min_tokens, max_gap_lines, None, |matches| matches)
}

/// Selects candidates by location and size before computing their fingerprints.
pub fn detect_selected(
    sources: &[DuplicationSource<'_>],
    min_tokens: usize,
    max_gap_lines: usize,
    eligible: Option<&dyn Fn(&CloneMatch) -> bool>,
    select: impl FnOnce(Vec<CloneMatch>) -> Vec<CloneMatch>,
) -> Vec<CloneMatch> {
    let mut matches = select(candidates(sources, min_tokens, max_gap_lines, eligible));
    let tokens_by_file: BTreeMap<_, _> = sources
        .iter()
        .map(|source| (source.file, source.tokens))
        .collect();
    for matched in &mut matches {
        for span in [&mut matched.first, &mut matched.second] {
            span.fingerprint = fingerprint(span, tokens_by_file[span.file.as_str()]);
        }
    }
    matches
}

fn candidates(
    sources: &[DuplicationSource<'_>],
    min_tokens: usize,
    max_gap_lines: usize,
    eligible: Option<&dyn Fn(&CloneMatch) -> bool>,
) -> Vec<CloneMatch> {
    let mut prepared = Vec::new();
    let mut file_by_id = Vec::new();
    let mut tokens_by_id = Vec::new();
    for source in sources {
        for segment in segments(source).filter(|segment| segment.len() >= min_tokens) {
            let tokens = segment
                .iter()
                .map(|token| token.token.clone())
                .collect::<Vec<_>>();
            let id = file_by_id.len().to_string();
            let mut input =
                PreparedSource::from_detection_tokens(id, "typescript".to_owned(), &tokens);
            input.track_renames(&tokens);
            prepared.push(input);
            file_by_id.push(source.file);
            tokens_by_id.push(segment);
        }
    }
    if prepared.is_empty() {
        return Vec::new();
    }
    let mut clones = detect_prepared(vec![prepared], min_tokens, 0, &PathFilters::default());
    clones.retain_mut(|matched| overlap::trim(matched, &tokens_by_id, min_tokens));
    let project = |matched: &cpd_core::models::CpdClone| {
        let mut first = clone_span(&matched.fragment_a, &file_by_id, matched.unmatched_lines[0]);
        let mut second = clone_span(&matched.fragment_b, &file_by_id, matched.unmatched_lines[1]);
        if second < first {
            std::mem::swap(&mut first, &mut second);
        }
        CloneMatch {
            first,
            second,
            token_count: matched.token_count,
            similarity: matched.similarity.unwrap_or(1.0),
        }
    };
    // Spans are ordered by file and source position. Adjacent ranges may touch.
    let disjoint = |m: &CloneMatch| {
        m.first.file != m.second.file || m.first.end_offset <= m.second.start_offset
    };
    let mut matches: Vec<_> = clones
        .iter()
        .map(project)
        .filter(disjoint)
        .filter(|matched| eligible.is_none_or(|keep| keep(matched)))
        .collect();
    if max_gap_lines > 0 {
        let gap_eligible = |candidate: &cpd_core::models::CpdClone| {
            let projection = project(candidate);
            disjoint(&projection) && eligible.is_none_or(|keep| keep(&projection))
        };
        let joined = gaps::joined_candidates(
            &clones,
            max_gap_lines,
            |candidate| gaps::rename_pairs(candidate, &tokens_by_id),
            eligible.map(|_| &gap_eligible as &dyn Fn(&cpd_core::models::CpdClone) -> bool),
        );
        matches.extend(joined.iter().map(project).filter(disjoint));
    }
    matches.sort_by(|left, right| {
        (&left.first, &left.second, left.token_count)
            .cmp(&(&right.first, &right.second, right.token_count))
            .then_with(|| left.similarity.total_cmp(&right.similarity))
    });
    matches.dedup();
    matches
}

fn segments<'a>(source: &DuplicationSource<'a>) -> impl Iterator<Item = &'a [SourceToken]> {
    let tokens = source.tokens;
    let mut segments = Vec::new();
    let mut start = 0;
    let mut previous_end = 0;
    for (index, token) in tokens.iter().enumerate() {
        let (first_line, last_line) = token.lines();
        let excluded = token.boundary
            || source
                .suppressed
                .iter()
                .any(|&(first, last)| first <= last_line && first_line <= last);
        let crosses_suppression = start < index
            && source
                .suppressed
                .iter()
                .any(|&(first, last)| previous_end < first && last < first_line);
        if excluded || crosses_suppression {
            segments.push(&tokens[start..index]);
            start = index + usize::from(excluded);
        }
        previous_end = last_line;
    }
    segments.push(&tokens[start..]);
    segments.into_iter().filter(|segment| !segment.is_empty())
}

fn clone_span(fragment: &Fragment, files: &[&str], unmatched: u32) -> CloneSpan {
    let source_id = fragment
        .source_id
        .parse::<usize>()
        .expect("prepared source IDs are indexes");
    CloneSpan {
        fingerprint: String::new(),
        file: files[source_id].to_owned(),
        start_line: fragment.start.line,
        start_offset: fragment.start.offset,
        end_offset: fragment.end.offset,
        end_line: fragment.end.line,
        matched_lines: (fragment.end.line - fragment.start.line + 1).saturating_sub(unmatched),
    }
}

fn fingerprint(span: &CloneSpan, tokens: &[SourceToken]) -> String {
    let start = tokens.partition_point(|token| token.token.start.offset < span.start_offset);
    let end = tokens.partition_point(|token| token.token.end.offset <= span.end_offset);
    let digest = tokens[start..end]
        .iter()
        .fold(0xCBF29CE484222325u64, |state, token| {
            (state ^ token.token.raw_hash).wrapping_mul(0x100000001B3)
        });
    format!("{digest:016x}")
}
