use super::{unknown_coverage, RelationCoverage, SchemaCoverageCategory, SchemaProvenance};
use crate::schema_state::CategoryCoverage;

/// What replay still knows about generated columns once the column list is unknown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum GeneratedColumns {
    /// No more than about the column list.
    #[default]
    AsColumns,
    /// No statement so far could change them, so the recorded ones are all there are.
    Kept,
    /// Kept until the statement at this file and line.
    LostAt(String, usize),
}

impl RelationCoverage {
    /// The first statement that may have changed which columns are generated, or how.
    pub fn generated_columns_gap(&self) -> Option<(&str, usize)> {
        match (&self.generated, &self.columns) {
            (_, CategoryCoverage::Proven) | (GeneratedColumns::Kept, _) => None,
            (GeneratedColumns::LostAt(file, line), _)
            | (GeneratedColumns::AsColumns, CategoryCoverage::Unknown { file, line, .. }) => {
                Some((file, *line))
            }
        }
    }

    pub(crate) fn lose_generated_columns(&mut self, at: &SchemaProvenance) {
        if self.generated == GeneratedColumns::Kept {
            self.generated = GeneratedColumns::LostAt(at.file.clone(), at.line);
        }
    }

    /// A statement that can change a column's type or presence, but not make one generated.
    pub(crate) fn mark_columns_unknown_keeping_generated(
        &mut self,
        reason: &str,
        at: &SchemaProvenance,
    ) {
        let kept = self.generated_columns_gap().is_none();
        self.mark_mutation_unknown(SchemaCoverageCategory::Columns, reason, at);
        if kept {
            self.generated = GeneratedColumns::Kept;
        }
    }

    pub(crate) fn force_columns_unknown(&mut self, reason: &str, at: &SchemaProvenance) {
        self.lose_generated_columns(at);
        self.columns = unknown_coverage(reason, at, false);
    }
}
