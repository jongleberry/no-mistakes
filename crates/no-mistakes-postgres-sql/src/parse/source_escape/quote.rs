use super::Cursor;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mask {
    None,
    Quote,
    Escapes,
}

impl Cursor<'_> {
    pub(super) fn quoted(
        &mut self,
        quote: char,
        escaped: bool,
        mask: Mask,
        output: &mut [u8],
    ) -> Option<usize> {
        self.next();
        while let Some(character) = self.peek() {
            let at = self.at;
            self.next();
            if escaped && character == '\\' {
                if mask == Mask::Escapes {
                    output[at] = b'_';
                }
                if matches!(
                    (mask, self.peek()),
                    (Mask::Quote, Some('\'')) | (Mask::Escapes, Some('\'' | '\\'))
                ) {
                    output[self.at] = b'_';
                }
                self.next();
            } else if character == quote {
                if self.peek() == Some(quote) {
                    self.next();
                } else {
                    return Some(at);
                }
            }
        }
        None
    }
}

/// Collapse doubled quotes while retaining escapes for the existing E decoder.
pub(super) fn plain_value(value: &str) -> String {
    let mut output = String::new();
    let mut characters = value.chars().peekable();
    while let Some(character) = characters.next() {
        output.push(character);
        if character == '\\' {
            // Closed E-mode strings cannot end in an incomplete escape.
            output.push(characters.next().unwrap());
        } else if character == '\'' && characters.peek() == Some(&'\'') {
            characters.next();
        }
    }
    output
}
