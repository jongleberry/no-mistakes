//! Resolve link targets after indexing every write, including later writes.
use no_mistakes_ts_facts::module_facts::arguments::PathAnchor;
use no_mistakes_ts_facts::{fx::FxHashMap, module_facts::arguments::PathOrigin};

type Parts = Vec<String>;
#[derive(Default)]
pub struct Index(FxHashMap<Parts, Vec<Option<Parts>>>);

impl Index {
    pub fn record(
        &mut self,
        destination: &PathOrigin,
        index: usize,
        target: Option<&PathOrigin>,
        value: Option<&str>,
    ) {
        let dest = &destination.atoms()[index];
        let paths = self.0.entry(dest.segments.clone()).or_default();
        let Some(target) = target else {
            paths.push(None);
            return;
        };
        let atoms = target.atoms();
        // A shared choice fixes the allocation, not the suffix. Nested loops
        // can select target and destination names independently.
        let same_choice = !dest.temp_choice.is_empty()
            && atoms.iter().all(|src| src.temp_choice == dest.temp_choice)
            && atoms.iter().any(|src| src.temp_sites == dest.temp_sites);
        // Require the same binding and invocation on every candidate, and
        // a matching alternative. Otherwise keep all possible suffixes.
        let paired = same_choice
            && !dest.suffix_choice.is_empty()
            && atoms
                .iter()
                .all(|src| src.suffix_choice.same_binding(&dest.suffix_choice))
            && atoms.iter().any(|src| {
                src.temp_sites == dest.temp_sites && src.suffix_choice.overlaps(&dest.suffix_choice)
            });
        paths.extend(
            atoms
                .iter()
                .filter(|src| !same_choice || src.temp_sites == dest.temp_sites)
                .filter(|src| !paired || src.suffix_choice.overlaps(&dest.suffix_choice))
                .map(|src| parts(src, dest, value)),
        );
    }
}

// Factory-local writes belong to all calls. Caller writes belong only to
// that invocation and descendants, never to sibling calls.
pub fn escaping(roots: &FxHashMap<Vec<u32>, Index>, id: &[u32]) -> Vec<Parts> {
    let indices: Vec<_> = (1..=id.len())
        .filter_map(|end| roots.get(&id[..end]))
        .collect();
    indices
        .iter()
        .flat_map(|index| &index.0)
        .filter(|(_, paths)| {
            let mut budget = 64;
            paths
                .iter()
                .any(|path| escapes(&indices, path.as_deref(), &mut budget))
        })
        .map(|(dest, _)| dest.clone())
        .collect()
}

// Resolve a linked prefix before consuming the suffix, especially "..".
// A cycle or exhausted traversal budget cannot prove containment.
fn escapes(indices: &[&Index], path: Option<&[String]>, budget: &mut usize) -> bool {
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
        let mut links = indices
            .iter()
            .filter_map(|index| index.0.get(&prefix))
            .flatten()
            .peekable();
        if links.peek().is_some() {
            return links.any(|link| {
                if *budget == 0 {
                    return true;
                }
                *budget -= 1;
                let next = link
                    .as_ref()
                    .map(|target| [target.as_slice(), &path[i + 1..]].concat());
                escapes(indices, next.as_deref(), budget)
            });
        }
    }
    false
}

fn parts(src: &PathOrigin, dest: &PathOrigin, value: Option<&str>) -> Option<Parts> {
    if src.dynamic || src.inexact_components || src.ambiguous_segments {
        return None;
    }
    if src.anchor == PathAnchor::Relative {
        let mut path = dest.segments.clone();
        path.pop()?;
        if let Some(raw) = value {
            path.extend(
                raw.split('/')
                    .filter(|s| !s.is_empty() && *s != ".")
                    .map(str::to_owned),
            );
        } else {
            // Folding can cancel a linked prefix before a parent step.
            if src.raw_parent_steps {
                return None;
            }
            path.extend_from_slice(&src.segments);
        }
        return Some(path);
    }
    (src.temp_sites == dest.temp_sites).then(|| src.segments.clone())
}
