use super::{ExprId, Key, List, Text};

pub(super) fn push_all<T>(buffer: &mut Vec<T>, items: impl IntoIterator<Item = T>) -> List {
    let start = buffer.len() as u32;
    buffer.extend(items);
    List {
        start,
        end: buffer.len() as u32,
    }
}

pub(super) fn properties(characters: &str, text_ends: &[u32], slice: &mut [(Key, ExprId)]) {
    let key = |prop| match prop {
        Key::Named(name) | Key::Getter(name) => (0u8, text_at(characters, text_ends, name)),
        Key::Computed => (1u8, ""),
        Key::Spread => (2u8, ""),
        Key::Setter(name) => (3u8, text_at(characters, text_ends, name)),
    };
    slice.sort_by(|(left, _), (right, _)| key(*left).cmp(&key(*right)));
}

pub(super) fn text_at<'a>(characters: &'a str, text_ends: &[u32], Text(id): Text) -> &'a str {
    let start = id.checked_sub(1).map_or(0, |prev| text_ends[prev as usize]);
    &characters[start as usize..text_ends[id as usize] as usize]
}
