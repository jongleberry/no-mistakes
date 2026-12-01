use super::{assignment, has_expansion, literal_word, ArithmeticValues, Word};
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
            let Some(value) = literal_word(word.raw) else {
                options = false;
                continue;
            };
            if options {
                if value == "--" {
                    options = false;
                    continue;
                }
                if let Some((enable, flags)) = flag(&value) {
                    if enable && flags.contains(['p', 'f', 'F']) {
                        return;
                    }
                    transform |= supports_case_attributes && enable && flags.contains(['l', 'u']);
                    continue;
                }
                options = false;
            }
            if transform {
                let name = assignment(&value)
                    .map(|(name, _)| name)
                    .or_else(|| identifier(&value).then_some(value.as_str()));
                if let Some(name) = name {
                    self.opaque.insert(name.to_owned());
                }
            } else if word.array_literal.is_none() {
                self.record_value(&value, Some(has_expansion(word.raw)));
            }
        }
    }
}
