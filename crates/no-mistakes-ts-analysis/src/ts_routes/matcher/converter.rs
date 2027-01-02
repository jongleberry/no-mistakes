use super::{segment, uuid, SegmentMatcher};

impl SegmentMatcher {
    pub(super) fn converter(&mut self, reference: &[&str], segment: &str, rest: &[&str]) -> bool {
        let Some((prefix, capture)) = segment.split_once('<') else {
            return false;
        };
        let Some((parameter, suffix)) = capture.split_once('>') else {
            return false;
        };
        let kind = parameter.split_once(':').map_or("str", |(kind, _)| kind);
        if kind == "path" {
            let state = (reference.len(), rest.len() + 1);
            if self.failed_states.contains(&state) {
                return false;
            }
            let first = match segment::parse_reference_segment(reference[0]) {
                Some(parts) => {
                    let (r_pre, _) = segment::outer_affixes(&parts);
                    if !(r_pre.starts_with(prefix) || prefix.starts_with(r_pre)) {
                        return false;
                    }
                    None
                }
                None => Some(match reference[0].strip_prefix(prefix) {
                    Some(first) => first,
                    None => return false,
                }),
            };
            for (i, part) in reference.iter().enumerate() {
                if part.is_empty() {
                    break;
                }
                let ok = if let Some(parts) = segment::parse_reference_segment(part) {
                    let (_, r_suf) = segment::outer_affixes(&parts);
                    r_suf.ends_with(suffix) || suffix.ends_with(r_suf)
                } else {
                    let last = if i == 0 { first.unwrap_or(part) } else { part };
                    last.strip_suffix(suffix)
                        .is_some_and(|s| i > 0 || !s.is_empty())
                };
                if ok && self.matches(&reference[i + 1..], rest) {
                    return true;
                }
            }
            self.failed_states.insert(state);
            return false;
        }
        if segment::parse_reference_segment(reference[0]).is_some() {
            return segment::converter_matches_dynamic(reference[0], prefix, suffix, kind)
                && self.matches(&reference[1..], rest);
        }
        let Some(first) = reference[0].strip_prefix(prefix) else {
            return false;
        };
        let Some(value) = first.strip_suffix(suffix).filter(|s| !s.is_empty()) else {
            return false;
        };
        let valid = match kind {
            "int" => value.bytes().all(|b| b.is_ascii_digit()),
            "slug" => value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "uuid" | "uuid-ci" => uuid::valid(value, kind),
            "str" => true,
            _ => false,
        };
        valid && self.matches(&reference[1..], rest)
    }
}
