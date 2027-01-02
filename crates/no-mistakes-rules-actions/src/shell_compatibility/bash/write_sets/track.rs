use super::super::super::lex::{identifier, Word};
use super::scope::{finish_scope, Scope, Writes};
use super::WriteSets;

pub(super) fn track_loop<'a>(
    index: usize,
    words: &[Word<'a>],
    stack: &mut Vec<Writes<'a>>,
    top_cond: &mut usize,
    summary: &mut WriteSets,
) -> Option<&'a str> {
    let mut iter = words
        .iter()
        .filter(|w| !w.redirect)
        .map(|w| w.raw)
        .skip_while(|s| matches!(*s, "!" | "then" | "else" | "do"));
    let keyword = iter.next();
    match keyword {
        Some("for" | "while" | "until" | "select") => {
            stack.push(Writes::new(index, Scope::Repeat));
            if matches!(keyword, Some("for" | "select")) {
                return iter.next().filter(|name| identifier(name));
            }
        }
        Some("done") if matches!(stack.last().map(|w| &w.scope), Some(Scope::Repeat)) => {
            if let Some(writes) = stack.pop() {
                finish_scope(summary, writes, stack.last_mut());
            }
        }
        Some("if" | "elif" | "case") => {
            let depth = stack
                .last_mut()
                .map_or(&mut *top_cond, |w| &mut w.cond_depth);
            *depth += usize::from(keyword != Some("elif"));
            if keyword != Some("case") && super::super::condition_loop(iter) {
                stack.push(Writes::new(index, Scope::Repeat));
            }
        }
        Some("fi" | "esac") => {
            let depth = stack
                .last_mut()
                .map_or(&mut *top_cond, |w| &mut w.cond_depth);
            *depth = depth.saturating_sub(1);
        }
        _ => {}
    }
    None
}
