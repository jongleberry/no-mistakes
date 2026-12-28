//! A memo belongs to one operation on a borrowed, immutable argument graph.
//! Allocation identities never escape that borrow or enter a helper cache key.

use super::SiteArg;
use crate::fx::FxHashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::embedded) enum Node {
    Object(*const (), bool),
    Array(*const ()),
}

pub(in crate::embedded) type Memo<T> = FxHashMap<Node, T>;

pub(in crate::embedded) type Pairs<T> = FxHashMap<(Node, Node), T>;

pub(in crate::embedded) trait Container {
    fn node(&self) -> Option<Node>;

    /// Ordered pairs preserve property order and the left arm's spread markers.
    fn pair<T: Clone>(
        &self,
        other: &Self,
        seen: &mut Pairs<T>,
        identical: impl FnOnce() -> T,
        compute: impl FnOnce(&mut Pairs<T>) -> T,
    ) -> T {
        let Some(key) = self.node().zip(other.node()) else {
            return compute(seen);
        };
        if key.0 == key.1 {
            return identical();
        }
        if let Some(answer) = seen.get(&key) {
            return answer.clone();
        }
        counter::visit();
        let answer = compute(seen);
        seen.insert(key, answer.clone());
        answer
    }

    fn memo<T: Clone>(&self, seen: &mut Memo<T>, compute: impl FnOnce(&mut Memo<T>) -> T) -> T {
        let Some(node) = self.node() else {
            return compute(seen);
        };
        if let Some(answer) = seen.get(&node) {
            return answer.clone();
        }
        counter::visit();
        let answer = compute(seen);
        seen.insert(node, answer.clone());
        answer
    }
}

impl Container for SiteArg {
    fn node(&self) -> Option<Node> {
        match self {
            Self::Object(props) => Some(Node::Object(props.as_ptr().cast(), false)),
            Self::OpenObject(props) => Some(Node::Object(props.as_ptr().cast(), true)),
            Self::Array(items) => Some(Node::Array(items.as_ptr().cast())),
            _ => None,
        }
    }
}

impl SiteArg {
    pub fn has_imported(&self) -> bool {
        self.any_leaf(|arg| matches!(arg, Self::Imported(_)))
    }

    pub(super) fn any_leaf(&self, test: fn(&Self) -> bool) -> bool {
        fn visit(arg: &SiteArg, test: fn(&SiteArg) -> bool, seen: &mut Memo<bool>) -> bool {
            arg.memo(seen, |seen| match arg {
                SiteArg::Object(props) | SiteArg::OpenObject(props) => {
                    props.iter().any(|(_, value)| visit(value, test, seen))
                }
                SiteArg::Array(items) => items.iter().any(|item| visit(item, test, seen)),
                _ => test(arg),
            })
        }
        visit(self, test, &mut Memo::default())
    }

    /// Resolve imports once per container, retaining sharing across arguments.
    pub fn resolve_imports(args: &[Self], mut resolve: impl FnMut(&str) -> Self) -> Vec<Self> {
        fn visit(
            arg: &SiteArg,
            resolve: &mut impl FnMut(&str) -> SiteArg,
            seen: &mut Memo<SiteArg>,
        ) -> SiteArg {
            arg.memo(seen, |seen| match arg {
                SiteArg::Imported(name) => resolve(name),
                SiteArg::Object(props) | SiteArg::OpenObject(props) => {
                    let mapped = props
                        .iter()
                        .map(|(key, value)| (key.clone(), visit(value, resolve, seen)))
                        .collect();
                    if matches!(arg, SiteArg::Object(_)) {
                        SiteArg::Object(mapped)
                    } else {
                        SiteArg::OpenObject(mapped)
                    }
                }
                SiteArg::Array(items) => SiteArg::Array(
                    items
                        .iter()
                        .map(|item| visit(item, resolve, seen))
                        .collect(),
                ),
                _ => arg.clone(),
            })
        }
        let mut seen = Memo::default();
        args.iter()
            .map(|arg| visit(arg, &mut resolve, &mut seen))
            .collect()
    }
}

#[cfg(not(test))]
mod counter {
    pub(super) fn visit() {}
}

#[cfg(test)]
mod counter;
#[cfg(test)]
mod tests;
