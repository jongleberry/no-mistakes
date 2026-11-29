use super::{FileCoverage, FunctionCoverage, FunctionGroupCoverage};
use std::borrow::Cow;
use std::collections::BTreeMap;

type Legacy = BTreeMap<String, FunctionCoverage>;
type Indexed = BTreeMap<u32, FunctionGroupCoverage>;

impl FileCoverage {
    pub fn functions_found(&self) -> usize {
        self.function_totals().0
    }

    pub fn functions_hit(&self) -> usize {
        self.function_totals().1
    }

    pub(crate) fn function_totals(&self) -> (usize, usize) {
        let (legacy, indexed) = self.resolved_functions();
        (
            legacy.len() + indexed.len(),
            legacy.values().filter(|function| function.hits > 0).count()
                + indexed.values().filter(|group| group.is_hit()).count(),
        )
    }

    fn resolved_functions(&self) -> (Cow<'_, Legacy>, Cow<'_, Indexed>) {
        let mut legacy = Cow::Borrowed(&self.functions);
        let mut indexed = Cow::Borrowed(&self.function_groups);
        if self.function_groups.is_empty() {
            return (legacy, indexed);
        }
        for (name, function) in &self.functions {
            let Some(line) = self.indexed_location(name, function.line) else {
                continue;
            };
            legacy.to_mut().remove(name);
            let group = indexed
                .to_mut()
                .get_mut(&line)
                .expect("location came from an indexed group");
            group.end_line = group.end_line.max(function.end_line);
            group.add_alias_hits(name, function.hits);
        }
        (legacy, indexed)
    }

    fn indexed_location(&self, alias: &str, location: Option<u32>) -> Option<u32> {
        if let Some(line) = location {
            return self.function_groups.contains_key(&line).then_some(line);
        }
        let mut groups = self
            .function_groups
            .iter()
            .filter(|(_, group)| group.aliases.contains_key(alias));
        let (&line, _) = groups.next()?;
        groups.next().is_none().then_some(line)
    }
}
