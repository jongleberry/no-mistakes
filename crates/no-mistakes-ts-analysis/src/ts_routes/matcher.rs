mod certainty;
mod converter;
mod segment;
mod segment_parse;
mod uuid;
pub use certainty::{match_certainty, navigation_suppressed_by_certain_page, MatchCertainty};
use rustc_hash::FxHashSet;
pub use segment::{dynamic_route_variant, has_affix_or_converter, is_dynamic_definition_segment};

/// Returns `true` if `reference` matches `defined_pattern`.
/// Preprocessing for `reference`:
/// - Strip trailing `/` (unless it IS `/`)
/// - Split at `?` and `#` and take the first part
///
/// Segment comparison:
/// - A bare `:name` parameter matches one non-empty segment
///   (including `:param` substituted references)
/// - Affixed dynamic segments (such as `:name.md`, `v-:id`, `{name}.json`) match
///   non-empty values and require fixed prefixes and suffixes to agree
/// - `:param?` matches zero or one non-empty segment
/// - Final `:param*` and `:param+` segments match zero or more and one or more
///   non-empty segments, respectively
/// - If `defined_pattern` segment is `*` → matches one non-empty segment, or one or more
///   remaining segments when it is the final pattern segment
/// - If `defined_pattern` segment is `**` → matches zero or more remaining segments
/// - A Django converter preserves literal text on either side. The path
///   converter may consume more than one segment.
/// - Otherwise: exact string equality (case-sensitive)
pub fn matches(reference: &str, defined_pattern: &str) -> bool {
    matches_with_mode(reference, defined_pattern, false)
}

/// A router may decode a request segment before matching it. Plans keep
/// both spellings and reject a path only if neither spelling can match.
pub fn matches_for_test_plan(reference: &str, defined_pattern: &str) -> bool {
    matches_with_mode(reference, defined_pattern, true)
}

fn matches_with_mode(reference: &str, defined_pattern: &str, test_plan: bool) -> bool {
    // Strip query and fragment from reference
    let ref_path = reference
        .split('?')
        .next()
        .unwrap_or(reference)
        .split('#')
        .next()
        .unwrap_or(reference);

    let at_root = ref_path == "/";
    // Strip trailing slash (unless it is the root "/")
    let ref_path = if ref_path.len() > 1 && ref_path.ends_with('/') {
        &ref_path[..ref_path.len() - 1]
    } else {
        ref_path
    };

    let ref_segs: Vec<&str> = ref_path.split('/').collect();
    let def_segs: Vec<&str> = defined_pattern.split('/').collect();

    if at_root && def_segs.first() == Some(&"") && can_omit(&def_segs[1..]) {
        return true;
    }
    SegmentMatcher {
        test_plan,
        ..SegmentMatcher::default()
    }
    .matches(&ref_segs, &def_segs)
}

/// Returns `true` if `reference` matches any pattern in `defined_patterns`.
pub fn matches_any(reference: &str, defined_patterns: &[String]) -> bool {
    defined_patterns.iter().any(|p| matches(reference, p))
}

#[derive(Default)]
struct SegmentMatcher {
    failed_states: FxHashSet<(usize, usize)>,
    test_plan: bool,
}

impl SegmentMatcher {
    fn matches(&mut self, reference: &[&str], defined: &[&str]) -> bool {
        match (reference, defined) {
            ([], remaining) => can_omit(remaining),
            (["**"], []) => true,
            (_, []) => false,
            (reference, [segment, rest @ ..]) if !rest.is_empty() && is_optional(segment) => {
                self.matches_optional(reference, rest)
            }
            (["**"], _) => true,
            (["*"], [segment]) => {
                is_dynamic_definition_segment(segment)
                    || segment.starts_with("<path:")
                    || uuid::capture(segment)
            }
            (["*"], _) => false,
            (reference, ["**", def_rest @ ..]) => {
                def_rest.is_empty()
                    || self.matches(reference, def_rest)
                    || self.matches(&reference[1..], defined)
            }
            (["**", ref_rest @ ..], defined) => {
                ref_rest.is_empty()
                    || self.matches(ref_rest, defined)
                    || self.matches(reference, &defined[1..])
            }
            (reference, [segment]) if segment.starts_with(':') && segment.ends_with(['*', '+']) => {
                reference.iter().all(|part| !part.is_empty())
            }
            ([ref_head, ref_rest @ ..], [def_head, def_rest @ ..])
                if self.single_segment_matches(ref_head, def_head) =>
            {
                self.matches(ref_rest, def_rest)
            }
            ([ref_head, ref_rest @ ..], ["*", def_rest @ ..]) if !ref_head.is_empty() => {
                def_rest.is_empty() || self.matches(ref_rest, def_rest)
            }
            (reference, [segment, rest @ ..]) if segment.contains('<') => {
                self.converter(reference, segment, rest)
            }
            _ => false,
        }
    }

    fn matches_optional(&mut self, reference: &[&str], rest: &[&str]) -> bool {
        let state = (reference.len(), rest.len() + 1);
        if self.failed_states.contains(&state) {
            return false;
        }
        let matched = (!reference[0].is_empty() && self.matches(&reference[1..], rest))
            || self.matches(reference, rest);
        if !matched {
            self.failed_states.insert(state);
        }
        matched
    }

    fn single_segment_matches(&self, reference: &str, defined: &str) -> bool {
        if reference == defined {
            return true;
        }
        if defined.contains('<') && defined.contains('>') {
            return false;
        }
        let Some(parts) = segment::parse_defined_segment(defined) else {
            return false;
        };
        if segment::matches_dynamic_segment(reference, &parts) {
            return true;
        }
        self.test_plan
            && reference.contains('%')
            && segment::matches_dynamic_segment(
                &percent_encoding::percent_decode_str(reference).decode_utf8_lossy(),
                &parts,
            )
    }
}

fn is_optional(segment: &str) -> bool {
    segment.starts_with(':') && segment.ends_with('?')
}

fn can_omit(segments: &[&str]) -> bool {
    segments.iter().enumerate().all(|(index, segment)| {
        *segment == "**"
            || is_optional(segment)
            || (index + 1 == segments.len() && segment.starts_with(':') && segment.ends_with('*'))
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
