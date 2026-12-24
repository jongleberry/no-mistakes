//! Partly literal URL bindings of a script and the scripts around it.

use super::super::assign::{reference_name, Bindings};
use super::super::words::Word;

/// One script's bindings, inside those of the scripts that enclose it.
#[derive(Clone, Copy)]
pub(super) struct Partial<'s> {
    pub(super) bindings: &'s Bindings,
    /// Lines of the step script above the one the bindings come from.
    pub(super) line_offset: usize,
    pub(super) outer: Option<&'s Partial<'s>>,
}

impl Partial<'_> {
    /// The URL that `operand` of `word`, on step line `line`, starts with. The
    /// innermost script that writes the name decides.
    pub(super) fn resolve(&self, word: &Word, operand: &str, line: usize) -> Option<String> {
        let offset = word.text.len() - operand.len();
        let (_, len) = [word.quoted_expansion, word.bare_expansion]
            .into_iter()
            .flatten()
            .find(|(start, _)| *start == offset)?;
        let (reference, suffix) = operand.split_at_checked(len)?;
        let name = reference_name(reference.strip_prefix('$')?);
        let mut level = Some(self);
        while let Some(scope) = level {
            let at = line - scope.line_offset;
            if scope.bindings.hides(name, at) {
                let value = scope.bindings.partial(name, at)?;
                return Some(format!("{value}{suffix}"));
            }
            level = scope.outer;
        }
        None
    }
}
