use crate::EmbeddedSqlFileFacts;
use std::collections::BTreeSet;

/// Import evidence for one application, counting only files with prepared facts.
#[derive(Default)]
pub struct ExecutorMatches {
    pub scanned: usize,
    pub factories: BTreeSet<String>,
    pub types: BTreeSet<String>,
}

impl ExecutorMatches {
    pub fn record(&mut self, file: &EmbeddedSqlFileFacts) {
        self.scanned += 1;
        self.factories
            .extend(file.matched_factory_names.iter().cloned());
        self.types.extend(file.matched_type_names.iter().cloned());
    }
}

#[cfg(test)]
mod tests;
