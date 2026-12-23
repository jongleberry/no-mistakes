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
            returned: false,
            dropped_markup: false,
        });
    }

    /// A returned value may be markup or other text rather than SQL. The rules
    /// judge that on the fragment's final text, once constants are filled in.
    pub(in crate::embedded::walk) fn push_returned_fragment(
        &mut self,
        line: u32,
        sql: String,
        expression: Option<&oxc_ast::ast::Expression<'_>>,
    ) {
        self.push_fragment(line, Some(sql), expression, None);
        if let Some(fragment) = self.fragments.last_mut() {
            fragment.returned = true;
        }
    }
}
