//! The construct that keeps a file from being judged statically, and its line,
//! so that a widened plan can name both.
use super::super::Parsed;
use syn::spanned::Spanned;

/// Ordered so that a tie on one line names the earlier kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in super::super::super) enum Kind {
    UnjudgeableMacro,
    UnjudgeableInclude,
    UnresolvedRead,
    ParseFailure,
    MacroDefinition,
}

/// The one condition to report for a file. A macro definition gives way to
/// anything else, because it does not widen an unchanged file.
#[derive(Default)]
pub(in super::super::super) struct Why(Option<(bool, usize, Kind)>);

impl Why {
    pub(in super::super::super) fn note(&mut self, kind: Kind, line: Option<usize>) {
        let item = (
            kind == Kind::MacroDefinition,
            line.unwrap_or(usize::MAX),
            kind,
        );
        self.0 = Some(self.0.map_or(item, |seen| seen.min(item)));
    }

    pub(in super::super::super) fn get(&self) -> Option<(Kind, Option<usize>)> {
        let (_, line, kind) = self.0?;
        Some((kind, (line != usize::MAX).then_some(line)))
    }
}

fn line(at: &impl Spanned) -> Option<usize> {
    Some(at.span().start().line)
}

impl Parsed {
    pub(in super::super) fn unresolved_read(&mut self, at: &impl Spanned) {
        self.unresolved_fixture_read = true;
        self.why.note(Kind::UnresolvedRead, line(at));
    }

    pub(in super::super) fn opaque_include(&mut self, at: &impl Spanned) {
        self.unjudgeable_include = true;
        self.why.note(Kind::UnjudgeableInclude, line(at));
    }

    pub(in super::super) fn opaque_macro(&mut self, at: &impl Spanned) {
        self.unjudgeable_test_macro = true;
        self.why.note(Kind::UnjudgeableMacro, line(at));
    }

    pub(in super::super) fn macro_definition(&mut self, at: &impl Spanned) {
        self.has_macro_def = true;
        self.why.note(Kind::MacroDefinition, line(at));
    }
}
