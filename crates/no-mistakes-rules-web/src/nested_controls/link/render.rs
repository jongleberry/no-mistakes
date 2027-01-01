//! Substitute the caller's children only at a returned children binding.

use super::{Key, Link};
use crate::nested_controls::extract::{Item, Render, Supply, UnanalyzableReason};
use no_mistakes_core::fx::FxHashSet;
use std::path::Path;

#[derive(Default, Clone)]
struct Evidence {
    controls: Vec<&'static str>,
    unknown: bool,
    forwards: bool,
}

impl Evidence {
    fn merge(&mut self, other: Self) {
        self.unknown |= other.unknown;
        self.forwards |= other.forwards;
        for tag in other.controls {
            if !self.controls.contains(&tag) {
                self.controls.push(tag);
            }
        }
    }
}

struct Walk {
    visiting: FxHashSet<Key>,
    remaining: usize,
}

impl Walk {
    fn new() -> Self {
        Self {
            visiting: FxHashSet::default(),
            remaining: 1024,
        }
    }
}

impl Link<'_> {
    pub(in super::super) fn expand(&self, path: &Path, item: &Item, deferred: bool) -> Vec<Item> {
        let Item::Rendered(tree, reason) = item else {
            return vec![item.clone()];
        };
        // Children under a callback or a foreign namespace are outside the
        // normal JSX use walk and must not be treated as empty.
        let marker = Evidence {
            unknown: deferred
                || !matches!(reason, UnanalyzableReason::WrapperTag(_))
                || !matches!(tree, Render::Call(..)),
            ..Default::default()
        };
        let result = self.evaluate(path, tree, &marker, &mut Walk::new());
        let mut items: Vec<_> = result.controls.into_iter().map(Item::Control).collect();
        if result.unknown {
            items.push(Item::Unanalyzable(reason.clone()));
        }
        items
    }

    /// The control tag of a component whose returned control provably
    /// forwards the caller's children, e.g. through a span component.
    pub(super) fn through_wrapper(&self, key: &Key) -> Option<&'static str> {
        let Render::Control(tag, content) = self.component(key)?.output.as_ref()? else {
            return None;
        };
        let marker = Evidence {
            forwards: true,
            ..Default::default()
        };
        let output = self.evaluate(&key.0, content, &marker, &mut Walk::new());
        (output.forwards && !output.unknown).then_some(tag)
    }

    fn evaluate(
        &self,
        path: &Path,
        tree: &Render,
        children: &Evidence,
        walk: &mut Walk,
    ) -> Evidence {
        let mut result = Evidence::default();
        if walk.remaining == 0 || walk.visiting.len() >= 48 {
            result.unknown = true;
            return result;
        }
        walk.remaining -= 1;
        match tree {
            Render::Text | Render::Absent => {}
            Render::Control(tag, _) => result.controls.push(tag),
            Render::Formatter(name) => {
                result.unknown = !self
                    .local(path, name, &mut FxHashSet::default(), true)
                    .is_some_and(|(file, name)| {
                        self.file(&file)
                            .is_some_and(|facts| facts.formatters.contains(&name))
                    });
            }
            Render::Unknown => result.unknown = true,
            Render::Children => return children.clone(),
            Render::Many(nodes) => {
                for node in nodes {
                    result.merge(self.evaluate(path, node, children, walk));
                }
            }
            Render::Call(name, content, supply) => {
                let supplied = self.evaluate(path, content, children, walk);
                return self
                    .call(path, name, supplied, *supply, walk)
                    .unwrap_or_else(|| Evidence {
                        unknown: true,
                        ..Default::default()
                    });
            }
        }
        result
    }

    fn call(
        &self,
        path: &Path,
        name: &str,
        mut supplied: Evidence,
        supply: Supply,
        walk: &mut Walk,
    ) -> Option<Evidence> {
        let key = self.local(path, name, &mut FxHashSet::default(), true)?;
        let component = self.component(&key)?;
        let output = component.output.as_ref()?;
        if !walk.visiting.insert(key.clone()) {
            return None;
        }
        if let Some(default) = &component.default {
            if matches!(supply, Supply::Missing) {
                supplied = self.evaluate(&key.0, default, &Evidence::default(), walk);
            } else if matches!(supply, Supply::Dynamic) {
                let fallback = self.evaluate(&key.0, default, &Evidence::default(), walk);
                supplied.unknown |= fallback.unknown || !fallback.controls.is_empty();
            }
        }
        let result = self.evaluate(&key.0, output, &supplied, walk);
        walk.visiting.remove(&key);
        Some(result)
    }
}
