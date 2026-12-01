use super::super::fragment_parse::{self, FragmentContext};
use crate::codebase::postgres::embedded::CallSqlFragment;
use crate::fx::FxHashSet;

/// The pieces of one assembled statement read together. A piece alone cannot
/// see the alias that consumes its star or the CTE that a later piece names.
pub(super) struct JoinedPieces {
    starts: Vec<usize>,
    narrowed: FxHashSet<usize>,
    context: FragmentContext,
}

impl JoinedPieces {
    pub(super) fn new(fragments: &[CallSqlFragment]) -> Self {
        let mut text = String::new();
        let mut starts = Vec::with_capacity(fragments.len());
        let mut line = 1;
        for fragment in fragments {
            starts.push(line);
            line += fragment.sql.matches('\n').count();
            text.push_str(&fragment.sql);
            text.push(' ');
        }
        Self {
            starts,
            narrowed: fragment_parse::narrowed_star_lines(&text).unwrap_or_default(),
            context: fragment_parse::parse_context(&text),
        }
    }

    pub(super) fn standalone() -> Self {
        Self {
            starts: vec![1],
            narrowed: FxHashSet::default(),
            context: FragmentContext::default(),
        }
    }

    pub(super) fn keeps(&self, index: usize, line: usize) -> bool {
        let start = self.starts.get(index).copied().unwrap_or(1);
        !self
            .narrowed
            .contains(&(start + line.max(1) - 1))
    }

    pub(super) fn declares_cte(&self, name: &str) -> bool {
        self.context.ctes.iter().any(|declared| declared == name)
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.context
            .ctes
            .iter()
            .chain(&self.context.derived_aliases)
            .any(|declared| declared == name)
    }
}
