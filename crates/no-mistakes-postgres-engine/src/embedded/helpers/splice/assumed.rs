//! Values that a finished call only assumes are not SQL.

use super::super::unpublish::unpublish;
use crate::embedded::placeholders::INTERNAL_PLACEHOLDER;
use crate::embedded::EmbeddedSqlCall;

/// Whether any text of `call` holds an interpolated value whose tag does not
/// bind every value. Such a tag writes a fragment into the text, so the value
/// may be SQL that is not visible here.
pub fn assumes_a_value(call: &EmbeddedSqlCall) -> bool {
    let assumes = |text: &str, positions: &[(u32, u32)]| {
        unpublish(text, positions).is_none_or(|sql| sql.contains(INTERNAL_PLACEHOLDER))
    };
    call.sql_text
        .iter()
        .any(|text| assumes(text, &call.recovered_placeholder_positions))
        || call
            .variants
            .iter()
            .any(|variant| assumes(&variant.sql_text, &variant.recovered_placeholder_positions))
}
