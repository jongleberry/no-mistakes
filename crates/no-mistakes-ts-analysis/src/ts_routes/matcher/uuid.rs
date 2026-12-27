// A final wildcard can stand for the whole segment, including any
// static text surrounding the capture.
pub(super) fn capture(segment: &str) -> bool {
    segment.contains("<uuid:") || segment.contains("<uuid-ci:")
}

pub(super) fn valid(value: &str, kind: &str) -> bool {
    // Template extraction can retain literal text around the placeholder.
    matches!(value, "*" | ":param")
        || (value.len() == 36
            && value.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit() && (kind == "uuid-ci" || !b.is_ascii_uppercase())
                }
            }))
}
