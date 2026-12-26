use super::super::diff::Script;
use super::super::options::CompiledRevisionPair;
use super::super::pairs_locate::emit;
use super::super::verdicts::Verdict;
use super::{PairContext, PairOutput};
use crate::script_line::yaml_line;

const UNREAD_NESTED_SCRIPT: &str = "uses shell-fed formatting or nested script syntax that \
    cannot be parsed statically, so configured revision flag pairs cannot be verified; simplify \
    the shell command or suppress this line";

pub(super) fn check_unread_flag_pairs(
    ctx: &PairContext<'_>,
    script: &Script<'_>,
    pairs: &[CompiledRevisionPair],
    out: &mut PairOutput<'_>,
) {
    for (script_line, text) in &script.unread {
        for pair in pairs {
            let CompiledRevisionPair::Flag { base, head } = pair else {
                continue;
            };
            if !has_flag_token(text, base) || !has_flag_token(text, head) {
                continue;
            }
            let line = yaml_line(ctx.located, script.source, *script_line, base);
            emit(
                ctx,
                line,
                &format!("flag pair `{base}` / `{head}`"),
                Verdict::Unanalyzable(UNREAD_NESTED_SCRIPT),
                out,
            );
        }
    }
}

fn has_flag_token(text: &str, flag: &str) -> bool {
    text.split(|ch: char| {
        ch.is_whitespace() || matches!(ch, ';' | '|' | '&' | '(' | ')' | '\'' | '"')
    })
    .any(|tok| {
        tok == flag
            || tok
                .strip_prefix(flag)
                .is_some_and(|rest| rest.starts_with('='))
    })
}
