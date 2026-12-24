/// How a step's shell reads its script.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Dialect {
    /// Not a download-integrity step: `$(...)` and backtick bodies are recorded
    /// for the caller, and no Bourne form is read. `literal`: the step's shell
    /// is not a Bourne one, so `\` escapes no quote.
    Plain {
        literal: bool,
    },
    Bourne,
    /// No `shell` on a runner that is not known, so it is `bash` or PowerShell:
    /// `$(...)` and `-c` scripts run in both and are judged, backticks are not.
    AnyRunner,
    /// A `shell` from an expression. Backticks, `$(...)` and `-c` scripts are
    /// not judged.
    Unknown,
    /// `$(...)` and `-c` scripts are judged. A backtick is an escape, and none
    /// of the Bourne forms is read.
    PowerShell,
    /// Any other shell, such as `python` or `cmd`. Nothing nested is judged.
    Other,
}

impl Dialect {
    /// The step's shell is not certainly a Bourne one, so `\` escapes no quote.
    pub(in super::super) fn literal_backslash(self) -> bool {
        match self {
            Self::Plain { literal } => literal,
            Self::Bourne => false,
            _ => true,
        }
    }

    /// `<(...)` and the list a `wget` reads from one, and, where `\` can
    /// escape, the escapes inside double quotes.
    pub(in super::super) fn reads_bourne_forms(self) -> bool {
        matches!(self, Self::Bourne | Self::AnyRunner | Self::Unknown)
    }

    pub(in super::super) fn reads_backticks(self) -> bool {
        matches!(self, Self::Plain { .. } | Self::Bourne)
    }

    /// `$(...)` bodies and `-c` scripts.
    pub(in super::super) fn reads_substitutions(self) -> bool {
        matches!(
            self,
            Self::Plain { .. } | Self::Bourne | Self::AnyRunner | Self::PowerShell
        )
    }
}
