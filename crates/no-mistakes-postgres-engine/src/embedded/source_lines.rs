//! Where each line of a literal's decoded text sits in the source. An escaped
//! `\n` starts no new source line.
use super::source_positions;

/// The source line of every line of `decoded`, whose raw text starts on `line`.
pub(crate) fn decoded_lines(raw: &str, decoded: &str, line: u32) -> Vec<u32> {
    let positions = source_positions::piece(raw, decoded, line, false);
    (1..=decoded.split('\n').count() as u32)
        .map(|row| {
            let position = positions
                .iter()
                .rev()
                .find(|position| position.sql_line <= row);
            position.map_or(line + row - 1, |position| {
                position.source_line + row - position.sql_line
            })
        })
        .collect()
}
