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
    /// Where to remove a stale function entry, and what to call it.
    pub(crate) fn stale_entry(
        &self,
        indexed: &IndexedBaselineEntry,
        baseline_file: Option<&str>,
    ) -> StaleEntry {
        if indexed.source == BaselineSource::File {
            return self.stale_row("entries", indexed, baseline_file);
        }
        let (file, line) = self.config.location("exceptions", indexed.index.into());
        StaleEntry {
            kind: "exceptions",
            file,
            line,
        }
    }

    /// The same for a row of one list in the baseline file.
    pub(crate) fn stale_row(
        &self,
        list: &str,
        indexed: &IndexedBaselineEntry,
        baseline_file: Option<&str>,
    ) -> StaleEntry {
        let line = |locate: &super::BaselineRows| locate(list, indexed.index);
        StaleEntry {
            kind: "baseline",
            file: baseline_file.unwrap_or(&indexed.entry.file).to_string(),
            line: self.baseline_rows.as_ref().map_or(1, line),
        }
    }
}
