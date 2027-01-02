//! Substitute the caller's children only at a returned children binding.

use super::{Key, Link};
use crate::nested_controls::extract::{
    Interactive, Item, Render, Supply, UnanalyzableReason, UncertainInteractive,
};
use no_mistakes_core::fx::FxHashSet;
use std::path::Path;

#[derive(Default, Clone)]
struct Evidence {
    controls: Vec<&'static str>,
    interactive: Vec<Interactive>,
    uncertain_interactive: Vec<UncertainInteractive>,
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
        for kind in other.interactive {
            if !self.interactive.contains(&kind) {
                self.interactive.push(kind);
            }
        }
        for uncertain in other.uncertain_interactive {
            if !self.uncertain_interactive.contains(&uncertain) {
                self.uncertain_interactive.push(uncertain);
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
    pub(in super::super) fn expand(
        &self,
        path: &Path,
        item: &Item,
        deferred: bool,
        check_interactive: bool,
    ) -> Vec<Item> {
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
        let result = self.evaluate(path, tree, &marker, &mut Walk::new(), check_interactive);
        let mut items: Vec<_> = result.controls.into_iter().map(Item::Control).collect();
        items.extend(result.interactive.into_iter().map(Item::Interactive));
        items.extend(
            result
                .uncertain_interactive
                .into_iter()
                .map(Item::UncertainInteractive),
        );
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
        let output = self.evaluate(&key.0, content, &marker, &mut Walk::new(), false);
        (output.forwards && !output.unknown).then_some(tag)
    }

    fn evaluate(
        &self,
        path: &Path,
        tree: &Render,
        children: &Evidence,
        walk: &mut Walk,
        check_interactive: bool,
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
            Render::Interactive(kind, content) => {
                if check_interactive {
                    result.interactive.push(*kind);
                }
                result.merge(self.evaluate(path, content, children, walk, check_interactive));
            }
            Render::UncertainInteractive(uncertain, content) => {
                if check_interactive {
                    result.uncertain_interactive.push(*uncertain);
                }
                result.merge(self.evaluate(path, content, children, walk, check_interactive));
            }
            Render::Unknown => result.unknown = true,
            Render::Field(local, field) => {
                result.unknown = !self.scalar_field(path, local, field).unwrap_or(false);
            }
            Render::Children => return children.clone(),
            Render::Many(nodes) => {
                for node in nodes {
                    result.merge(self.evaluate(path, node, children, walk, check_interactive));
                }
            }
            Render::Call(name, content, supply) => {
                let supplied = self.evaluate(path, content, children, walk, check_interactive);
                return self
                    .call(path, name, supplied, *supply, walk, check_interactive)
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
        check_interactive: bool,
    ) -> Option<Evidence> {
        let key = self.local(path, name, &mut FxHashSet::default(), true)?;
        let component = self.component(&key)?;
        let output = component.output.as_ref()?;
        if !walk.visiting.insert(key.clone()) {
            return None;
        }
        if let (Some(default), Supply::Missing | Supply::Dynamic) = (&component.default, supply) {
            let fallback = self.evaluate(
                &key.0,
                default,
                &Evidence::default(),
                walk,
                check_interactive,
            );
            if matches!(supply, Supply::Missing) {
                supplied = fallback;
            } else {
                supplied.unknown |= fallback.unknown
                    || !fallback.controls.is_empty()
                    || !fallback.interactive.is_empty()
                    || !fallback.uncertain_interactive.is_empty();
            }
        }
        let result = self.evaluate(&key.0, output, &supplied, walk, check_interactive);
        walk.visiting.remove(&key);
        Some(result)
    }
}
