//! The texts that a call loses when only the first of its variants is kept.
use super::sentinel;
use crate::embedded::placeholders::{internal_placeholder, publish_placeholders};
use crate::embedded::{EmbeddedSqlCall, QueryStart};

/// The text of each variant, when `publish_call` is about to keep only the first.
pub(crate) fn every_start(call: &EmbeddedSqlCall) -> Option<Vec<QueryStart>> {
    let texts = || call.variants.iter().map(|variant| &variant.sql_text);
    (texts().len() > 1 && texts().any(|text| sentinel::contains(text))).then(|| {
        let start = |text: &String| QueryStart {
            bind_rows_only: false,
            sql: publish_placeholders(marked(text)),
            open: true,
        };
        texts().map(start).collect()
    })
}

/// `text` with a marker of an unread value for each helper that was not found.
pub(crate) fn marked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for (index, (range, _)) in sentinel::find_all(text).into_iter().enumerate() {
        out.push_str(&text[cursor..range.start]);
        out.push_str(&internal_placeholder(index + 1));
        cursor = range.end;
    }
    out.push_str(&text[cursor..]);
    out
}
