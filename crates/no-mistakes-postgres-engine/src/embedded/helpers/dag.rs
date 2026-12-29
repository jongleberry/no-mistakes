//! A memo belongs to one operation on a borrowed, immutable argument graph.
//! Allocation identities never escape that borrow or enter a helper cache key.

use super::SiteArg;
use crate::fx::FxHashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::embedded) enum Node {
    Object(*const (), bool),
    Array(*const ()),
    Choice(*const ()),
    Call(*const ()),
    Read(*const ()),
    Results(*const ()),
    Writes(*const ()),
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
            Self::CallResults(names) => Some(Node::Results(names.as_ptr().cast())),
            Self::WrittenImports(names) => Some(Node::Writes(names.as_ptr().cast())),
            Self::Choice(items) => Some(Node::Choice(items.as_ptr().cast())),
            Self::AfterRead(read) => Some(Node::Read(std::sync::Arc::as_ptr(read).cast())),
            Self::ImportedCall(call) => Some(Node::Call(std::sync::Arc::as_ptr(call).cast())),
            Self::Array(items) => Some(Node::Array(items.as_ptr().cast())),
            _ => None,
        }
    }
}

impl SiteArg {
    pub(super) fn any_leaf(&self, test: fn(&Self) -> bool) -> bool {
        fn visit(arg: &SiteArg, test: fn(&SiteArg) -> bool, seen: &mut Memo<bool>) -> bool {
            arg.memo(seen, |seen| {
                test(arg)
                    || match arg {
                        SiteArg::AfterRead(read) => visit(&read.1, test, seen),
                        SiteArg::Object(props) | SiteArg::OpenObject(props) => {
                            props.iter().any(|(_, value)| visit(value, test, seen))
                        }
                        SiteArg::Choice(items) | SiteArg::Array(items) => {
                            items.iter().any(|item| visit(item, test, seen))
                        }
                        _ => false,
                    }
            })
        }
        visit(self, test, &mut Memo::default())
    }

    pub fn is_data(&self) -> bool {
        !self.any_leaf(|v| {
            !matches!(
                v,
                Self::Object(_)
                    | Self::Array(_)
                    | Self::ProvenScalar
                    | Self::Literal(_)
                    | Self::Bool(_)
                    | Self::Null
                    | Self::Undefined
            )
        })
    }

    pub fn resolve_imports(args: &[Self], mut resolve: impl FnMut(&str) -> Self) -> Vec<Self> {
        Self::resolve_imports_with(args, false, |arg, _| match arg {
            Self::Imported(name) => resolve(name),
            _ => Self::Hidden,
        })
    }

    /// Resolve imports once per container, retaining sharing across arguments.
    pub fn resolve_imports_with(
        args: &[Self],
        collapse: bool,
        mut resolve: impl FnMut(&Self, &[Self]) -> Self,
    ) -> Vec<Self> {
        fn visit(
            arg: &SiteArg,
            collapse: bool,
            resolve: &mut impl FnMut(&SiteArg, &[SiteArg]) -> SiteArg,
            seen: &mut Memo<SiteArg>,
        ) -> SiteArg {
            arg.memo(seen, |seen| match arg {
                SiteArg::Imported(_) | SiteArg::CallResults(_) | SiteArg::WrittenImports(_) => {
                    resolve(arg, &[])
                }
                SiteArg::AfterRead(read) => {
                    let value = visit(&read.1, collapse, resolve, seen);
                    resolve(arg, &[value])
                }
                SiteArg::ImportedCall(call) => {
                    let args = call
                        .1
                        .iter()
                        .map(|a| visit(a, collapse, resolve, seen))
                        .collect::<Vec<_>>();
                    resolve(arg, &args)
                }
                SiteArg::Choice(_) if collapse => SiteArg::Hidden,
                SiteArg::Choice(items) => SiteArg::Choice(
                    items
                        .iter()
                        .map(|v| visit(v, collapse, resolve, seen))
                        .collect(),
                ),
                SiteArg::Object(props) | SiteArg::OpenObject(props) => {
                    let mapped = props
                        .iter()
                        .map(|(key, value)| (key.clone(), visit(value, collapse, resolve, seen)))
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
                        .map(|item| visit(item, collapse, resolve, seen))
                        .collect(),
                ),
                _ => arg.clone(),
            })
        }
        let mut seen = Memo::default();
        args.iter()
            .map(|arg| visit(arg, collapse, &mut resolve, &mut seen))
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
