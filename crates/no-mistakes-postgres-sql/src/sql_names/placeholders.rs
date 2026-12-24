//! Names that a `format` template fills in at run time, as in `DROP INDEX %I`.
use super::normalize_identifier;

/// Stands for a `%I` of the template.
pub(crate) const DYNAMIC_IDENTIFIER: &str = "dynamic_identifier";
/// Stands for a `%s` of the template.
pub(crate) const DYNAMIC_VALUE: &str = "dynamic_value";

/// Whether a template fills in a part of `written`.
pub fn is_dynamic(written: &str) -> bool {
    let written = written.to_ascii_lowercase();
    written.contains(DYNAMIC_IDENTIFIER) || written.contains(DYNAMIC_VALUE)
}

/// Whether a statement that writes `written` can mean the object `name`. The parts that a
/// template fills in can be any text, so `votes_%s` can mean `votes_post_id_idx`.
pub fn may_name(written: &str, name: &str) -> bool {
    let written = normalize_identifier(written).replace(DYNAMIC_VALUE, DYNAMIC_IDENTIFIER);
    let name = name.trim_matches('"');
    let Some((start, rest)) = written.split_once(DYNAMIC_IDENTIFIER) else {
        return written.eq_ignore_ascii_case(name);
    };
    let name = name.to_ascii_lowercase();
    let (middle, end) = rest.rsplit_once(DYNAMIC_IDENTIFIER).unwrap_or(("", rest));
    let Some(mut open) = name
        .strip_prefix(&start.to_ascii_lowercase())
        .and_then(|name| name.strip_suffix(&end.to_ascii_lowercase()))
    else {
        return false;
    };
    middle.split(DYNAMIC_IDENTIFIER).all(|part| {
        let found = open.split_once(&part.to_ascii_lowercase());
        open = found.map_or("", |(_, after)| after);
        found.is_some()
    })
}
