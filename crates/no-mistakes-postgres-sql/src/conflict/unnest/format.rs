//! Display helpers for synthetic unaliased `unnest(...)` positional column markers.
pub(super) const UNNEST_POS_PREFIX: &str = "\"__nm_unnest_pos_";

/// Return the 1-based position label if `expression` is a synthetic unaliased `unnest` marker.
pub fn unnest_position_label(expression: &str) -> Option<&str> {
    expression
        .strip_prefix(UNNEST_POS_PREFIX)?
        .strip_suffix('"')
}

/// Replace synthetic unaliased `unnest` markers inside a rendered expression for diagnostics.
pub fn format_unnest_positions(expression: &str) -> String {
    if let Some(position) = unnest_position_label(expression) {
        return position.to_string();
    }
    let mut out = String::with_capacity(expression.len());
    let mut rest = expression;
    while let Some(start) = rest.find(UNNEST_POS_PREFIX) {
        out.push_str(&rest[..start]);
        let after_prefix = &rest[start + UNNEST_POS_PREFIX.len()..];
        let Some(end) = after_prefix.find('"') else {
            out.push_str(&rest[start..]);
            return out;
        };
        out.push_str("column ");
        out.push_str(&after_prefix[..end]);
        rest = &after_prefix[end + 1..];
    }
    out.push_str(rest);
    out
}
