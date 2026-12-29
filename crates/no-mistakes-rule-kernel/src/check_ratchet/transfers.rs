use super::{fingerprint, BaselineEntry, BaselineReport};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const KIND: &str = "advisory:complexity";

#[derive(Debug, Serialize)]
pub struct MoveLocation {
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComplexityMove {
    pub symbol: String,
    pub fingerprint: String,
    pub sources: Vec<String>,
    pub candidates: Vec<MoveLocation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer_id: Option<String>,
}

impl ComplexityMove {
    pub fn diagnostic(&self) -> String {
        let locations = self
            .candidates
            .iter()
            .map(|c| format!("{}:{}", c.file, c.line))
            .collect::<Vec<_>>()
            .join(", ");
        let sources = self.sources.join(", ");
        match &self.transfer_id {
            Some(id) => format!("Stale complexity allowance for {} in {sources} matches {locations}. Confirm with no-mistakes check --write-baseline --transfer {id}",self.symbol),
            None => format!("Ambiguous stale complexity allowance for {} in {sources}. Candidates: {locations}. No transfer available.",self.symbol),
        }
    }
}

impl BaselineReport {
    /// The move diagnostic already accounts for these stale entries.
    pub fn stale_without_moves(&self) -> impl Iterator<Item = &BaselineEntry> {
        let moved: BTreeSet<_> = self
            .complexity_moves
            .iter()
            .map(|m| &m.fingerprint)
            .collect();
        self.stale.iter().filter(move |e| {
            e.kind != KIND || !e.analysis_profiles.is_empty() || !moved.contains(&e.fingerprint)
        })
    }

    // Only compare unmatched named functions. A legacy line digest or an
    // anonymous ordinal cannot establish a qualified symbol across files.
    pub fn find_complexity_moves(&mut self) {
        let mut groups = BTreeMap::new();
        for entry in &self.stale {
            if entry.kind == KIND && entry.analysis_profiles.is_empty() {
                groups
                    .entry(entry.fingerprint.as_str())
                    .or_insert_with(Vec::new)
                    .push(entry);
            }
        }
        if groups.is_empty() {
            return;
        }
        let occupied: BTreeSet<_> = self
            .baselined
            .iter()
            .chain(&self.exempted)
            .filter(|s| s.kind == KIND)
            .map(|s| s.fingerprint.as_str())
            .collect();
        let mut destinations = BTreeMap::new();
        for site in &self.new {
            if let (Some(name), Some(line)) = (&site.complexity_symbol, site.line) {
                if groups.contains_key(site.fingerprint.as_str()) {
                    destinations
                        .entry((site.fingerprint.as_str(), name))
                        .or_insert_with(Vec::new)
                        .push(MoveLocation {
                            file: site.file.clone(),
                            line,
                        });
                }
            }
        }
        for ((fp, symbol), candidates) in destinations {
            let entries = &groups[fp];
            let transfer_id = match (&entries[..], &candidates[..]) {
                ([old], [new])
                    if old.count == 1 && old.file != new.file && !occupied.contains(fp) =>
                {
                    Some(fingerprint([&self.baseline_file, fp, &old.file, &new.file]))
                }
                _ => None,
            };
            self.complexity_moves.push(ComplexityMove {
                symbol: symbol.clone(),
                fingerprint: fp.to_owned(),
                sources: entries.iter().map(|e| e.file.clone()).collect(),
                candidates,
                transfer_id,
            });
        }
    }

    pub fn transfer(&self, id: u128, entries: &mut [BaselineEntry]) -> Result<()> {
        let token = format!("{id:032x}");
        let mut matches = self
            .complexity_moves
            .iter()
            .filter(|m| m.transfer_id.as_ref() == Some(&token));
        let Some(m) = matches.next() else {
            anyhow::bail!("no unique complexity move matches this transfer ID. Run check again");
        };
        ensure!(matches.next().is_none(), "ambiguous complexity transfer ID");
        let entry = entries
            .iter_mut()
            .find(|e| {
                e.kind == KIND
                    && e.file == m.sources[0]
                    && e.fingerprint == m.fingerprint
                    && e.analysis_profiles.is_empty()
            })
            .expect("stale entry came from this baseline");
        entry.file.clone_from(&m.candidates[0].file);
        entries.sort();
        Ok(())
    }
}
