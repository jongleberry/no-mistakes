use std::borrow::Cow;

pub(super) fn indentation_prefix(line: &[u8], expected: usize) -> Option<(usize, usize)> {
    let mut columns = 0;
    for (index, byte) in line.iter().enumerate() {
        columns = match byte {
            b' ' => columns + 1,
            b'\t' => columns + 4 - (columns % 4),
            _ => return None,
        };
        if columns >= expected {
            return Some((index + 1, columns - expected));
        }
    }
    None
}

pub(super) fn strip_prefix<'line>(
    line: Cow<'line, [u8]>,
    consumed: usize,
    residual_spaces: usize,
) -> Cow<'line, [u8]> {
    if residual_spaces == 0 {
        return match line {
            Cow::Borrowed(line) => Cow::Borrowed(&line[consumed..]),
            Cow::Owned(mut line) => {
                line.drain(..consumed);
                Cow::Owned(line)
            }
        };
    }
    let mut normalized = Vec::with_capacity(residual_spaces + line.len() - consumed);
    normalized.resize(residual_spaces, b' ');
    normalized.extend_from_slice(&line[consumed..]);
    Cow::Owned(normalized)
}

pub(super) fn indentation_columns(line: &[u8]) -> usize {
    line.iter().fold(0, |columns, byte| match byte {
        b'\t' => columns + 4 - (columns % 4),
        _ => columns + 1,
    })
}
