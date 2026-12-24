use std::ops::Range;

/// Text that takes the place of a piece of the manifest.
pub(super) struct Edit {
    pub(super) range: Range<usize>,
    pub(super) text: String,
    /// The text holds the targets of a helper call.
    pub(super) is_call: bool,
}

/// The source in `range` with the edits in it, which are in order.
pub(super) fn apply(source: &str, range: Range<usize>, edits: &[Edit]) -> String {
    let mut text = String::new();
    let mut position = range.start;
    for edit in edits {
        text.push_str(&source[position..edit.range.start]);
        text.push_str(&edit.text);
        position = edit.range.end;
    }
    text.push_str(&source[position..range.end]);
    text
}
