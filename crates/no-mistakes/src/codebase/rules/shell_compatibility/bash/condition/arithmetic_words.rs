use super::super::super::lex::{command_words, Word};
use super::super::assign::single_word;
use super::vars::{arith_body, is_arith_cmp};

pub(super) fn visit_arithmetic(
    words: &[Word<'_>],
    on_write: &mut dyn FnMut(&str),
    mut scan: impl FnMut(&str, &mut dyn FnMut(&str)),
) {
    let mut cmd = command_words(words);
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
                    scan(raw, on_write);
                }
            }
        } else if first.raw == "let" {
            for arg in cmd {
                let raw = single_word(arg.raw);
                scan(raw.as_deref().unwrap_or(arg.raw), on_write);
            }
        }
    }
    super::arith::scan_subscript_writes(words, on_write, &mut scan);
    for word in words {
        super::arith::scan_inline_arith_writes(word.raw, on_write, &mut scan);
    }
}
