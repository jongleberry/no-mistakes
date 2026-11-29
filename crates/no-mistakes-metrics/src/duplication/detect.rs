use super::SourceToken;
use cpd_core::detect::{detect_prepared, merge_gapped_clones, PathFilters, PreparedSource};
use cpd_core::models::Fragment;
use serde::Serialize;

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
    let mut prepared = Vec::new();
    let mut file_by_id = Vec::new();
    for source in sources {
        for segment in segments(source).filter(|segment| segment.len() >= min_tokens) {
            let tokens = segment
                .iter()
                .map(|token| token.0.clone())
                .collect::<Vec<_>>();
            let id = file_by_id.len().to_string();
            let mut input =
                PreparedSource::from_detection_tokens(id, "typescript".to_owned(), &tokens);
            input.track_renames(&tokens);
            prepared.push(input);
            file_by_id.push((source.file, segment));
        }
    }
    if prepared.is_empty() {
        return Vec::new();
    }
    let mut clones = detect_prepared(vec![prepared], min_tokens, 0, &PathFilters::default());
    if max_gap_lines > 0 {
        // Keep exact fragments available when a folder rejects the joined similarity.
        let joined = merge_gapped_clones(clones.clone(), max_gap_lines);
        clones.extend(
            joined
                .into_iter()
                .filter(|candidate| candidate.similarity.is_some()),
        );
    }
    let mut matches = clones
        .into_iter()
        .map(|matched| {
            let mut first =
                clone_span(&matched.fragment_a, &file_by_id, matched.unmatched_lines[0]);
            let mut second =
                clone_span(&matched.fragment_b, &file_by_id, matched.unmatched_lines[1]);
            if second < first {
                std::mem::swap(&mut first, &mut second);
            }
            CloneMatch {
                first,
                second,
                token_count: matched.token_count,
                similarity: matched.similarity.unwrap_or(1.0),
            }
        })
        .collect::<Vec<_>>();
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
        let excluded = source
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

fn clone_span(fragment: &Fragment, files: &[(&str, &[SourceToken])], unmatched: u32) -> CloneSpan {
    let source_id = fragment
        .source_id
        .parse::<usize>()
        .expect("prepared source IDs are indexes");
    let segment = files[source_id].1;
    let hashes = &segment[fragment.range[0] as usize..=fragment.range[1] as usize];
    let digest = hashes.iter().fold(0xCBF29CE484222325u64, |state, token| {
        (state ^ token.0.raw_hash).wrapping_mul(0x100000001B3)
    });
    CloneSpan {
        fingerprint: format!("{digest:016x}"),
        file: files[source_id].0.to_owned(),
        start_line: fragment.start.line,
        start_offset: fragment.start.offset,
        end_offset: fragment.end.offset,
        end_line: fragment.end.line,
        matched_lines: (fragment.end.line - fragment.start.line + 1).saturating_sub(unmatched),
    }
}
