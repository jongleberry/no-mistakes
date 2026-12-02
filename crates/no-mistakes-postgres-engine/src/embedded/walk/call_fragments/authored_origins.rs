use super::ScopeVisitor;
use crate::embedded::{helpers::sentinel, source_positions::origins, unpublished_sql_text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    pub(super) fn note_authored_builder(
        &mut self,
        name: &str,
        init: &Expression<'_>,
        sql: Option<&str>,
    ) {
        if !self.exact_sql_origins || !matches!(init, Expression::TaggedTemplateExpression(_)) {
            return;
        }
        let Some(sql) = sql.filter(|sql| unpublished_sql_text(init).as_deref() == Some(*sql))
        else {
            return;
        };
        let Some(identity) = self
            .lookup(name)
            .and_then(|binding| binding.builder_identity)
        else {
            return;
        };
        let authored = origins::expression(init, self.source, sql);
        if authored.len() == sql.len() {
            self.call_fragment_state
                .authored_builders
                .insert(identity, (sql.to_owned(), authored.into_boxed_slice()));
        }
    }

    pub(in crate::embedded::walk) fn authored_builder_origins(
        &self,
        argument: &Expression<'_>,
        sql: &str,
    ) -> Option<Vec<u32>> {
        let Expression::Identifier(identifier) = unwrap_ts_wrappers(argument) else {
            return None;
        };
        let identity = self.lookup(identifier.name.as_str())?.builder_identity?;
        let (text, origins) = self.call_fragment_state.authored_builders.get(&identity)?;
        let suffix = sql.strip_prefix(text)?;
        let holes = sentinel::find_all(suffix);
        if holes.iter().map(|(range, _)| range.len()).sum::<usize>() != suffix.len() {
            return None;
        }
        let sites = self.imported_sites.borrow();
        let mut authored = origins.to_vec();
        for (range, index) in holes {
            let origin = sites.source_offset(index)?;
            authored.extend(std::iter::repeat_n(origin, range.len()));
        }
        Some(authored)
    }
}
