pub mod site_identity;
use no_mistakes_rule_kernel::finding::RuleFinding;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocatedRuleFinding {
    pub finding: RuleFinding,
    pub source_offset: Option<usize>,
    /// Keeps two places in one inserted text apart once they share a line.
    pub inserted_row: usize,
}

impl From<RuleFinding> for LocatedRuleFinding {
    fn from(finding: RuleFinding) -> Self {
        Self {
            finding,
            source_offset: None,
            inserted_row: 0,
        }
    }
}

#[derive(Debug, Default)]
pub struct PostgresFindings(pub Vec<LocatedRuleFinding>);

impl PostgresFindings {
    pub fn push(&mut self, finding: RuleFinding) {
        self.0.push(finding.into());
    }

    pub fn push_at(&mut self, finding: RuleFinding, source_offset: Option<usize>) {
        self.push_inserted(finding, source_offset, 0);
    }

    pub fn push_inserted(
        &mut self,
        finding: RuleFinding,
        source_offset: Option<usize>,
        inserted_row: usize,
    ) {
        self.0.push(LocatedRuleFinding {
            finding,
            source_offset,
            inserted_row,
        });
    }

    pub fn extend<T: Into<LocatedRuleFinding>>(
        &mut self,
        findings: impl IntoIterator<Item = T>,
    ) {
        self.0.extend(findings.into_iter().map(Into::into));
    }

    pub fn get_mut(&mut self, index: usize) -> &mut RuleFinding {
        &mut self.0[index].finding
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn sort(&mut self) {
        self.0.sort();
        self.0.dedup();
    }

    pub fn finish(mut self) -> Vec<RuleFinding> {
        self.sort();
        self.0.into_iter().map(|located| located.finding).collect()
    }
}

impl IntoIterator for PostgresFindings {
    type Item = LocatedRuleFinding;
    type IntoIter = std::vec::IntoIter<LocatedRuleFinding>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl FromIterator<LocatedRuleFinding> for PostgresFindings {
    fn from_iter<T: IntoIterator<Item = LocatedRuleFinding>>(findings: T) -> Self {
        Self(findings.into_iter().collect())
    }
}

pub fn site_suffixes<'a>(
    sites: impl Iterator<Item = (&'a RuleFinding, &'a str, (usize, usize))> + Clone,
    kind: &str,
) -> Vec<Option<String>> {
    let mut totals = std::collections::BTreeMap::new();
    let mut coordinates = std::collections::BTreeMap::new();
    for (finding, origin, position) in sites.clone() {
        *totals.entry(finding).or_insert(0usize) += 1;
        coordinates
            .entry((finding, origin, position))
            .or_insert((0usize, 0usize))
            .0 += 1;
    }
    sites
        .map(|(finding, origin, position)| {
            if totals[&finding] < 2 {
                return None;
            }
            let (total, ordinal) = coordinates.get_mut(&(finding, origin, position)).unwrap();
            let tie = if *total > 1 {
                *ordinal += 1;
                format!("; site {ordinal}")
            } else {
                String::new()
            };
            Some(format!(
                " ({kind} at SQL {}:{} from {origin}{tie})",
                position.0, position.1
            ))
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "postgres_findings_tests.rs"]
mod tests;
