use super::{assignment, commands, values, word, Effects};
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn command_effects(code: &[&Token], located: &[&TokenWithSpan]) -> Effects {
    let mut terms = values(located, false);
    if word(code[0], "FETCH") {
        if let Some(at) = commands::fetch_into(&code[1..]) {
            terms.add_list(&code[at + 2..], &located[at + 2..]);
        }
    } else if word(code[0], "GET") {
        for range in commands::diagnostic_targets(code).into_iter().flatten() {
            terms.add(&located[range]);
        }
    }
    terms
}

impl Effects {
    pub(super) fn add(&mut self, located: &[&TokenWithSpan]) {
        let tokens = located.iter().map(|token| (*token).clone()).collect();
        if let Some(expression) = assignment::parse_value(tokens) {
            self.expressions.push(expression);
        } else {
            self.opaque = true;
        }
    }

    pub(super) fn add_list(&mut self, code: &[&Token], located: &[&TokenWithSpan]) {
        let mut start = 0;
        for part in assignment::comma_parts(code).into_iter().flatten() {
            let end = start + part.len();
            self.add(&located[start..end]);
            start = end + 1;
        }
    }
}
