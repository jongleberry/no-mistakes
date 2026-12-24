use super::options::CompiledComplexityOptions;
use no_mistakes_rule_kernel::baseline::{BaselineSource, IndexedBaselineEntry};

pub(crate) struct StaleEntry {
    pub(crate) kind: &'static str,
    pub(crate) file: String,
    pub(crate) line: usize,
}

impl StaleEntry {
    /// The entry of a disabled file stays at that file, so its comment hides the finding and
    /// counts as used. The config or the baseline is out of reach of that comment.
    pub(crate) fn unless_disabled(mut self, named: &str, disabled: &dyn Fn(&str) -> bool) -> Self {
        if disabled(named) {
            (self.file, self.line) = (named.to_string(), 1);
        }
        self
    }
}

impl CompiledComplexityOptions {
    /// Where to remove a stale entry, and what to call it.
    pub(crate) fn stale_entry(
        &self,
        indexed: &IndexedBaselineEntry,
        baseline_file: Option<&str>,
    ) -> StaleEntry {
        let entry = &indexed.entry;
        let index = self.exceptions.iter().position(|exception| {
            (&exception.file, &exception.symbol) == (&entry.file, &entry.symbol)
        });
        let (kind, (file, line)) = match (indexed.source, index) {
            (BaselineSource::Inline, Some(index)) => (
                "exceptions",
                self.config.location("exceptions", index.into()),
            ),
            _ => {
                let file = baseline_file.unwrap_or(&entry.file);
                ("baseline", (file.to_string(), 1))
            }
        };
        StaleEntry { kind, file, line }
    }
}
