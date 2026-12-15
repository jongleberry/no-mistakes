use anyhow::Result;
use globset::{GlobBuilder, GlobMatcher};
use no_mistakes_workflow_topology::ci_graph::glob::{
    normalize_github_glob as rewrite_github_glob, selected_by as eval_selected_by, split_negation,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PredicateQuantifier {
    Some,
    Every,
}

#[derive(Clone, Debug)]
pub struct CompiledGlob {
    negate: bool,
    matcher: GlobMatcher,
}

pub fn compile_patterns(patterns: &[String]) -> Result<Vec<CompiledGlob>> {
    patterns
        .iter()
        .map(|pattern| {
            let (negate, glob) = split_negation(pattern);
            let matcher = GlobBuilder::new(&normalize_github_glob(glob))
                .literal_separator(true)
                .build()?
                .compile_matcher();
            Ok(CompiledGlob { negate, matcher })
        })
        .collect()
}

pub fn selected_by(globs: &[CompiledGlob], path: &str) -> bool {
    eval_selected_by(globs, path, |glob| (&glob.matcher, glob.negate))
}

pub fn selected_by_paths_filter(
    predicates: &[Vec<CompiledGlob>],
    quantifier: PredicateQuantifier,
    path: &str,
) -> bool {
    match quantifier {
        PredicateQuantifier::Some => predicates
            .iter()
            .any(|predicate| predicate_matches(predicate, path)),
        PredicateQuantifier::Every => {
            !predicates.is_empty()
                && predicates
                    .iter()
                    .all(|predicate| predicate_matches(predicate, path))
        }
    }
}

pub(super) fn compile_pattern_predicates(
    patterns: &[Vec<String>],
) -> Result<Vec<Vec<CompiledGlob>>> {
    patterns
        .iter()
        .map(|predicate| compile_patterns(predicate))
        .collect()
}

fn predicate_matches(predicate: &[CompiledGlob], path: &str) -> bool {
    predicate.iter().any(|glob| glob.predicate_matches(path))
}

impl CompiledGlob {
    fn predicate_matches(&self, path: &str) -> bool {
        self.matcher.is_match(path) != self.negate
    }
}

fn normalize_github_glob(pattern: &str) -> String {
    expand_double_star_segment(pattern).unwrap_or_else(|| rewrite_github_glob(pattern))
}

fn expand_double_star_segment(pattern: &str) -> Option<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i + 1 < chars.len() {
        if chars[i] == '*'
            && chars[i + 1] == '*'
            && chars.get(i + 2).is_some_and(|ch| *ch != '/')
            && (i == 0 || chars[i - 1] == '/')
        {
            let tail_start = i + 2;
            let segment_end = chars[tail_start..]
                .iter()
                .position(|ch| *ch == '/')
                .map(|offset| tail_start + offset)
                .unwrap_or(chars.len());
            let prefix: String = chars[..i].iter().collect();
            let segment_tail: String = chars[tail_start..segment_end].iter().collect();
            let suffix: String = chars[segment_end..].iter().collect();
            return Some(format!(
                "{prefix}{{*{segment_tail},**/*{segment_tail}}}{suffix}"
            ));
        }
        i += 1;
    }
    None
}
