use rustc_hash::FxHashSet;

/// Returns `true` if `reference` matches `defined_pattern`.
/// Preprocessing for `reference`:
/// - Strip trailing `/` (unless it IS `/`)
/// - Split at `?` and `#` and take the first part
///
/// Segment comparison:
/// - If `defined_pattern` segment starts with `:` → matches any single non-empty segment
///   (including `:param` substituted references)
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
    matches_segments(&ref_segs, &def_segs)
}

/// Returns `true` if `reference` matches any pattern in `defined_patterns`.
pub fn matches_any(reference: &str, defined_patterns: &[String]) -> bool {
    defined_patterns.iter().any(|p| matches(reference, p))
}

fn matches_segments(reference: &[&str], defined: &[&str]) -> bool {
    SegmentMatcher::default().matches(reference, defined)
}

#[derive(Default)]
struct SegmentMatcher {
    failed_states: FxHashSet<(usize, usize)>,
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
                    || segment.starts_with("<uuid:")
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
                if single_segment_matches(ref_head, def_head) =>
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

    fn converter(&mut self, reference: &[&str], segment: &str, rest: &[&str]) -> bool {
        let Some((prefix, capture)) = segment.split_once('<') else {
            return false;
        };
        let Some((parameter, suffix)) = capture.split_once('>') else {
            return false;
        };
        let kind = parameter.split_once(':').map_or("str", |(kind, _)| kind);
        let Some(first) = reference[0].strip_prefix(prefix) else {
            return false;
        };
        if kind == "path" {
            // A path can stop at any segment boundary before a literal tail.
            // Memoize failed suffixes when several converters share a route.
            let state = (reference.len(), rest.len() + 1);
            if self.failed_states.contains(&state) {
                return false;
            }
            for (i, part) in reference.iter().enumerate() {
                if part.is_empty() {
                    break;
                }
                let last = if i == 0 { first } else { part };
                if last
                    .strip_suffix(suffix)
                    .is_some_and(|s| i > 0 || !s.is_empty())
                    && self.matches(&reference[i + 1..], rest)
                {
                    return true;
                }
            }
            self.failed_states.insert(state);
            return false;
        }
        let Some(value) = first.strip_suffix(suffix).filter(|s| !s.is_empty()) else {
            return false;
        };
        let valid = match kind {
            "int" => value.bytes().all(|b| b.is_ascii_digit()),
            "slug" => value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "uuid" => {
                value.len() == 36
                    && value.bytes().enumerate().all(|(i, b)| {
                        if matches!(i, 8 | 13 | 18 | 23) {
                            b == b'-'
                        } else {
                            b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
                        }
                    })
            }
            "str" => true,
            _ => false,
        };
        valid && self.matches(&reference[1..], rest)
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
}

fn single_segment_matches(reference: &str, defined: &str) -> bool {
    reference == defined
        || (defined.starts_with(':') && !reference.is_empty())
        || (reference == "*" && is_dynamic_definition_segment(defined))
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

fn is_dynamic_definition_segment(segment: &str) -> bool {
    segment.starts_with(':') || segment == "*" || segment == "**"
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
