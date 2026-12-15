//! Resolve link targets after indexing every write, including later writes.
use super::{ArgumentValue, FxHashMap, PathOrigin};
use crate::codebase::ts_source::module_facts::arguments::PathAnchor;

type Parts = Vec<String>;
#[derive(Default)]
pub(super) struct Index(FxHashMap<Parts, Vec<Option<Parts>>>);

impl Index {
    pub(super) fn record(
        &mut self,
        destination: &PathOrigin,
        index: usize,
        target: Option<&PathOrigin>,
        value: Option<&ArgumentValue>,
    ) {
        let dest = &destination.atoms()[index];
        let paths = self.0.entry(dest.segments.clone()).or_default();
        let Some(target) = target else {
            paths.push(None);
            return;
        };
        let atoms = target.atoms();
        // Only pair alternatives when both expressions share the same choice.
        if atoms.len() == destination.atoms().len()
            && !dest.temp_choice.is_empty()
            && atoms[index].temp_choice == dest.temp_choice
        {
            paths.push(parts(&atoms[index], dest, value));
        } else {
            paths.extend(atoms.iter().map(|src| parts(src, dest, value)));
        }
    }

    pub(super) fn escaping(&self) -> Vec<Parts> {
        self.0
            .iter()
            .filter(|(_, paths)| {
                let mut budget = 64;
                paths
                    .iter()
                    .any(|path| self.escapes(path.as_deref(), &mut budget))
            })
            .map(|(dest, _)| dest.clone())
            .collect()
    }

    // Resolve a linked prefix before consuming the suffix, especially "..".
    // A cycle or exhausted traversal budget cannot prove containment.
    fn escapes(&self, path: Option<&[String]>, budget: &mut usize) -> bool {
        let Some(path) = path else { return true };
        let mut prefix = Vec::new();
        for (i, part) in path.iter().enumerate() {
            if part == ".." {
                if prefix.pop().is_none() {
                    return true;
                }
                continue;
            }
            prefix.push(part.clone());
            if let Some(links) = self.0.get(&prefix) {
                return links.iter().any(|link| {
                    if *budget == 0 {
                        return true;
                    }
                    *budget -= 1;
                    let next = link
                        .as_ref()
                        .map(|target| [target.as_slice(), &path[i + 1..]].concat());
                    self.escapes(next.as_deref(), budget)
                });
            }
        }
        false
    }
}

fn parts(src: &PathOrigin, dest: &PathOrigin, value: Option<&ArgumentValue>) -> Option<Parts> {
    if src.dynamic || src.inexact_components || src.ambiguous_segments {
        return None;
    }
    if src.anchor == PathAnchor::Relative {
        let mut path = dest.segments.clone();
        path.pop()?;
        if let Some(ArgumentValue::Scalar(serde_json::Value::String(raw))) = value {
            path.extend(
                raw.split('/')
                    .filter(|s| !s.is_empty() && *s != ".")
                    .map(str::to_owned),
            );
        } else {
            path.extend_from_slice(&src.segments);
        }
        return Some(path);
    }
    (src.temp_sites == dest.temp_sites).then(|| src.segments.clone())
}
