use super::scope::Handle;

/// Anything without a composition of its own: a rebound value, an ambiguous
/// transaction slot or a fully unknown one.
pub(super) fn opaque(handle: &Handle) -> bool {
    !matches!(
        handle,
        Handle::Text { .. } | Handle::Builder(_) | Handle::Query(_)
    )
}

/// A parameter handle as text; every other handle stays as it is.
pub(super) fn input_text(handle: &Handle) -> Option<Handle> {
    if !matches!(handle, Handle::Input { .. }) {
        return None;
    }
    super::text::handle_text(handle).map(|(id, text)| Handle::Text { id, text })
}
