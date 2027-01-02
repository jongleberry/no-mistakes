use super::lexical_scope::lexical_scope;
use std::cell::OnceCell;
use std::ops::Range;
use tree_sitter::Node;

#[derive(Debug)]
pub(super) enum BindingScope<'a> {
    Ready {
        range: Range<usize>,
        visible_from: usize,
    },
    Lazy {
        declarator_end: usize,
        scope_node: Node<'a>,
        member: bool,
        range: OnceCell<Range<usize>>,
    },
}

impl<'a> BindingScope<'a> {
    pub(super) fn ready(range: Range<usize>, visible_from: usize) -> Self {
        Self::Ready {
            range,
            visible_from,
        }
    }

    pub(super) fn lazy(declarator: Node<'a>, scope_node: Node<'a>, member: bool) -> Self {
        Self::Lazy {
            declarator_end: declarator.end_byte(),
            scope_node,
            member,
            range: OnceCell::new(),
        }
    }

    pub(super) fn range(&self) -> &Range<usize> {
        match self {
            Self::Ready { range, .. } => range,
            Self::Lazy {
                scope_node,
                member,
                range,
                ..
            } => range.get_or_init(|| lexical_scope(*scope_node, *member)),
        }
    }

    pub(super) fn visible_from(&self) -> usize {
        match self {
            Self::Ready { visible_from, .. } => *visible_from,
            Self::Lazy {
                declarator_end,
                member,
                ..
            } => {
                if *member {
                    self.range().start
                } else {
                    *declarator_end
                }
            }
        }
    }
}
