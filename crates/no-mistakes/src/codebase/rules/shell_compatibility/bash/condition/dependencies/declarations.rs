use super::{array_assignment, literal_word, ArithmeticValues, Word};
use crate::codebase::rules::shell_compatibility::{bash::guard::flag, lex::identifier};

impl ArithmeticValues {
    pub(super) fn record_declarations<'a, 'src: 'a>(
        &mut self,
        words: impl Iterator<Item = &'a Word<'src>>,
        supports_case_attributes: bool,
    ) {
        let mut options = true;
        let mut transform = false;
        for word in words {
            let decoded = literal_word(word.raw);
            if decoded.is_none() && word.array_literal.is_none() {
                options = false;
                continue;
            }
            let value = decoded.as_deref().unwrap_or(word.raw);
            if options {
                if value == "--" {
                    options = false;
                    continue;
                }
                if let Some((enable, flags)) = flag(value) {
                    if enable && flags.contains(['p', 'f', 'F']) {
                        return;
                    }
                    transform |= supports_case_attributes && enable && flags.contains(['l', 'u']);
                    continue;
                }
                options = false;
            }
            if transform {
                let name = array_assignment(value)
                    .map(|(name, _)| name)
                    .or_else(|| identifier(value).then_some(value));
                if let Some(name) = name {
                    self.opaque.insert(name.to_owned());
                }
            } else {
                self.record_value(word, decoded.as_deref());
            }
        }
    }
}
