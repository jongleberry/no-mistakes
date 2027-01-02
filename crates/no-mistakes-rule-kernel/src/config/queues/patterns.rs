use regex::RegexSet;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct QueueWaitPatterns {
    patterns: Vec<String>,
    compiled: Arc<RegexSet>,
    prefixes: Arc<[String]>,
}

impl Default for QueueWaitPatterns {
    fn default() -> Self {
        Self {
            patterns: Vec::new(),
            compiled: Arc::new(RegexSet::empty()),
            prefixes: Arc::default(),
        }
    }
}

impl PartialEq for QueueWaitPatterns {
    fn eq(&self, other: &Self) -> bool {
        self.patterns == other.patterns
    }
}

impl Eq for QueueWaitPatterns {}

impl QueueWaitPatterns {
    pub fn new(mut patterns: Vec<String>) -> Result<Self, String> {
        patterns.sort();
        patterns.dedup();
        let compiled = RegexSet::new(&patterns)
            .map_err(|error| format!("invalid queues.factories.enqueueAndWaitPatterns: {error}"))?;
        let prefixes = patterns
            .iter()
            .map(|pattern| {
                // Every possible match must contain this literal. Empty means
                // the expression cannot safely exclude any file.
                regex_syntax::parse(pattern)
                    .ok()
                    .map(|hir| regex_syntax::hir::literal::Extractor::new().extract(&hir))
                    .and_then(|seq| {
                        std::str::from_utf8(seq.longest_common_prefix()?)
                            .ok()
                            .map(str::to_owned)
                    })
                    .unwrap_or_default()
            })
            .collect();
        Ok(Self {
            prefixes,
            patterns,
            compiled: Arc::new(compiled),
        })
    }

    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// Escapes can spell a matching name without its literal prefix.
    pub fn may_match_source(&self, source: &str) -> bool {
        !self.is_empty()
            && (source.contains('\\') || self.prefixes.iter().any(|prefix| source.contains(prefix)))
    }

    pub fn matches(&self, name: &str) -> bool {
        self.compiled.is_match(name)
    }

    pub(super) fn merge(&mut self, other: &Self) -> Result<(), String> {
        if other.is_empty() || self == other {
            return Ok(());
        }
        *self = Self::new(
            self.patterns
                .iter()
                .chain(&other.patterns)
                .cloned()
                .collect(),
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
