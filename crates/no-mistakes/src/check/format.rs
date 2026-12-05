use no_mistakes::cli::Format;

/// `check` output formats: the shared ones plus GitHub Actions annotations.
#[derive(Debug, Clone, Copy, PartialEq, clap::ValueEnum)]
pub(crate) enum CheckFormat {
    /// JSON object. Default is per command; `resolve_format` uses JSON when stdout is not a terminal.
    Json,
    /// Markdown nested bullet list.
    Md,
    /// YAML document with the same structure as JSON.
    Yml,
    /// One relative path per line (for shell `$()` substitution).
    Paths,
    /// Indented tree. Default is per command; `resolve_format` uses this on a terminal.
    Human,
    /// One `::error`/`::warning` workflow command per finding.
    Github,
}

impl CheckFormat {
    pub(super) fn shared(self) -> Option<Format> {
        match self {
            Self::Json => Some(Format::Json),
            Self::Md => Some(Format::Md),
            Self::Yml => Some(Format::Yml),
            Self::Paths => Some(Format::Paths),
            Self::Human => Some(Format::Human),
            Self::Github => None,
        }
    }
}
