use super::{
    kind::Frontend,
    load::rel,
    view::{Facts, View},
};
use crate::codebase::lang_frontends::rust_members::items::{Origin, Usage};
#[path = "rust_targets.rs"]
mod matching;
use matching::targets;
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Debug, Default, Serialize)]
pub(crate) struct Selection {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<Candidate>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ambiguous: bool,
    #[serde(skip)]
    pub paths: BTreeMap<PathBuf, u32>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Candidate {
    #[serde(skip)]
    origin: Option<Origin>,
    pub symbol: String,
    pub line: u32,
    pub kind: &'static str,
    references: references::References,
}

#[path = "rust_references.rs"]
mod references;
use references::Reference;

impl Selection {
    pub fn write(&self, out: &mut dyn std::io::Write) -> std::io::Result<()> {
        if self.ambiguous {
            writeln!(out, "Ambiguous Rust name. Matching items:")?;
        }
        for item in &self.candidates {
            writeln!(out, "  {} (line {})", item.symbol, item.line)?;
            for r in item.references.values() {
                let label = if r.uncertain { " (uncertain)" } else { "" };
                writeln!(out, "    {}:{}{label}", r.file, r.line)?;
            }
        }
        Ok(())
    }

    pub fn includes_free(&self) -> bool {
        self.candidates.is_empty() || self.candidates.iter().any(|c| !c.symbol.contains("::"))
    }

    pub(super) fn add_alias_references(&mut self, view: &View, path: &std::path::Path, name: &str) {
        let Facts::Lang(facts, project, _) = &view.facts else {
            return;
        };
        let file = rel(path, &view.root);
        if let Some(m) = project(facts).rust_members.get(path) {
            for u in &m.items.uses {
                if u.name == name
                    && matches!(
                        u.form,
                        crate::codebase::lang_frontends::rust_members::items::Form::Path(_)
                    )
                {
                    self.alias(&file, u);
                }
            }
        }
    }

    fn alias(&mut self, file: &str, usage: &Usage) {
        for c in &mut self.candidates {
            if !c.symbol.contains("::") {
                c.references.insert(Reference {
                    file: file.to_owned(),
                    line: usage.line,
                    uncertain: c.origin.is_none() || c.origin != usage.origin,
                });
            }
        }
    }

    pub(super) fn resolve(view: &View, query: &str) -> Self {
        let mut result = Self::default();
        let Facts::Lang(facts, project, _) = &view.facts else {
            return result;
        };
        if view.frontend() != Frontend::Rust {
            return result;
        }
        let map = project(facts);
        let Some(root) = map.rust_members.get(&view.abs_file) else {
            return result;
        };
        let (owner, name) = query
            .rsplit_once("::")
            .map_or((None, query), |(o, n)| (Some(o), n));
        let mut defs: Vec<_> = root
            .items
            .definitions
            .iter()
            .filter(|d| d.name == name)
            .collect();
        if owner.is_none() && defs.len() <= 1 && !defs.iter().any(|d| d.trait_member) {
            return result;
        }
        defs.sort_by_key(|d| d.line);
        let direct = view.reference_files(name);
        let mut paths = direct.clone();
        paths.insert(view.abs_file.clone());
        if defs.iter().any(|d| d.trait_member) {
            paths.extend(
                map.rust_members
                    .iter()
                    .filter(|(_, m)| {
                        m.items
                            .uses
                            .iter()
                            .any(|u| u.name == name && matching::implementation(&defs, u))
                    })
                    .map(|(path, _)| path.clone()),
            );
        }
        for d in &defs {
            if let Some(o) = &d.owner {
                paths.extend(view.reference_files(o));
            }
            result.candidates.push(Candidate {
                origin: d.origin.clone(),
                symbol: d
                    .owner
                    .as_ref()
                    .map_or_else(|| name.to_string(), |o| format!("{o}::{name}")),
                kind: d.kind,
                line: d.line,
                references: references::References::default(),
            });
        }
        for path in paths {
            let Some(m) = map.rust_members.get(&path) else {
                continue;
            };
            let file = rel(&path, &view.root);
            let mut placed = false;
            for usage in m
                .items
                .uses
                .iter()
                .filter(|u| u.name == name || m.renamed_to(name).any(|a| a == u.name))
            {
                let (indices, uncertain) =
                    targets(&defs, usage, |o, n| m.renamed_to(o).any(|a| a == n));
                placed |= !indices.is_empty();
                for index in indices {
                    result.candidates[index].references.insert(Reference {
                        file: file.clone(),
                        line: usage.line,
                        uncertain: uncertain
                            || usage.origin.is_none()
                            || usage.origin != defs[index].origin,
                    });
                }
            }
            if direct.contains(&path) && (!placed || m.has_opaque_ref(name)) {
                let line = super::lines::first_name_line(&view.sources, &path, name).unwrap_or(1);
                for c in &mut result.candidates {
                    c.references.insert(Reference {
                        file: file.clone(),
                        line,
                        uncertain: true,
                    });
                }
            }
        }
        result
            .candidates
            .retain(|c| owner.is_none() || c.symbol == query);
        result.ambiguous = result.candidates.len() > 1;
        for c in &result.candidates {
            for r in c.references.values() {
                result
                    .paths
                    .entry(view.root.join(&r.file))
                    .and_modify(|l| *l = (*l).min(r.line))
                    .or_insert(r.line);
            }
        }
        result
    }
}
