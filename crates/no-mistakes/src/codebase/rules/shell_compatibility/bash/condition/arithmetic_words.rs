use super::super::super::lex::{assignment, command_words, Word};
use super::super::assign::single_word;
use super::dependencies::literal_word;
use super::vars::{arith_body, is_arith_cmp};

pub(super) fn visit_arithmetic(
    words: &[Word<'_>],
    on_write: &mut dyn FnMut(&str),
    mut scan: impl FnMut(&str, &mut dyn FnMut(&str)),
) {
    let mut cmd = command_words(words).skip_while(|word| assignment(word.raw).is_some());
    if let Some(first) = cmd.next() {
        if let Some(expr) = arith_body(first.raw) {
            scan(expr, on_write);
        } else if first.raw == "for" {
            if let Some(expr) = cmd.next().and_then(|w| arith_body(w.raw)) {
                scan(expr, on_write);
            }
        } else if first.raw == "[[" {
            let rest: Vec<&str> = cmd.map(|w| w.raw).collect();
            for (idx, raw) in rest.iter().enumerate() {
                let adj_op = (idx > 0 && is_arith_cmp(rest[idx - 1]))
                    || rest.get(idx + 1).is_some_and(|next| is_arith_cmp(next));
                if adj_op {
                    let operand = literal_word(raw);
                    scan(operand.as_deref().unwrap_or(raw), on_write);
                }
            }
        } else if first.raw == "let" {
            for arg in cmd {
                let raw = literal_word(arg.raw);
                scan(raw.as_deref().unwrap_or(arg.raw), on_write);
            }
        }
    }
    super::arith::scan_subscript_writes(words, on_write, &mut scan);
    for word in words {
        super::arith::scan_inline_arith_writes(word.raw, on_write, &mut scan);
    }
}

pub(super) fn visit_variable_test_subscripts(words: &[&Word<'_>], mut visit: impl FnMut(&str)) {
    let words = if words.first().is_some_and(|word| word.raw == "!") {
        &words[1..]
    } else {
        words
    };
    if !words
        .first()
        .is_some_and(|word| matches!(word.raw, "[[" | "[" | "test"))
    {
        return;
    }
    for pair in words.windows(2) {
        let operator = pair[0].raw;
        if operator == "-v" || matches!(single_word(operator).as_deref(), Some("-v")) {
            if let Some(value) = single_word(pair[1].raw) {
                if let Some(subscript) = super::arith::indexed_subscript(&value) {
                    visit(subscript);
                }
            }
        }
    }
}
