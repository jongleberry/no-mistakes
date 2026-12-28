use super::expressions::UNREADABLE_PART;
use super::playwright::is_page;
use super::{Value, Values};
use crate::playwright_urls::callee::is_candidate_url;

/// Whether a non-URL helper argument can still be an unreadable destination.
pub(super) fn is_unreadable(slot: &Values, value: Value, texts: &[String]) -> bool {
    match value {
        Value::Unknown => !slot.iter().any(is_page),
        Value::Text(id) => {
            let text = &texts[id as usize];
            !is_candidate_url(text) && text.contains(UNREADABLE_PART)
        }
        _ => false,
    }
}
