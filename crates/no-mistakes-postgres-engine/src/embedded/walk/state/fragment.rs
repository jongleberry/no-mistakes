use super::ScopeVisitor;
use crate::embedded::EmbeddedSqlFragment;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn push_fragment(
        &mut self,
        line: u32,
        sql_text: Option<String>,
        expression: Option<&oxc_ast::ast::Expression<'_>>,
        append_site: Option<u32>,
    ) {
        let variants = expression
            .and_then(|expression| self.recover_variants(expression))
            .filter(|values| {
                values
                    .iter()
                    .all(|value| value.value == super::super::variants::ValueKind::Sql)
            })
            .unwrap_or_default()
            .into_iter()
            .map(|value| value.publish())
            .collect();
        self.fragment_variants.push(variants);
        self.fragment_sites.push(append_site);
        self.fragments.push(EmbeddedSqlFragment {
            line,
            sql_text,
            recovered_placeholder_positions: Vec::new(),
        });
    }

    /// A returned value may be markup or other text rather than SQL.
    pub(in crate::embedded::walk) fn push_returned_fragment(
        &mut self,
        line: u32,
        sql: String,
        expression: &oxc_ast::ast::Expression<'_>,
    ) {
        if !no_mistakes_postgres_sql::statement_start::can_start_statement(&sql) {
            self.non_statement_lines.insert(line);
        }
        self.push_fragment(line, Some(sql), Some(expression), None);
    }
}
