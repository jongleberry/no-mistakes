use crate::postgres::EmbeddedSqlFileFacts;
use no_mistakes_core::codebase::ts_source::{
    byte_offset_to_line, covering_host_directive, javascript_directives, HostDirective,
};
use oxc_ast::ast::Program;
use std::cell::OnceCell;

/// The comments of the program at hand, so that `check` counts the queries that its
/// shared filter would keep.
pub(super) struct Comments<'a, 'p> {
    source: &'a str,
    program: &'a Program<'p>,
    found: OnceCell<Vec<HostDirective>>,
}

impl<'a, 'p> Comments<'a, 'p> {
    pub(super) fn new(source: &'a str, program: &'a Program<'p>) -> Self {
        Self {
            source,
            program,
            found: OnceCell::new(),
        }
    }

    /// Marks the queries that every rule of this options profile suppresses.
    pub(super) fn mark_suppressed(&self, facts: &mut EmbeddedSqlFileFacts) {
        if !self.source.contains("no-mistakes-disable-") {
            return;
        }
        let rules = &facts.postgres_rule_ids;
        let sites = facts.unproven_member_queries.iter_mut().chain(
            facts
                .pending_relative
                .diagnostic_member_queries
                .values_mut(),
        );
        for site in sites {
            let found = self
                .found
                .get_or_init(|| javascript_directives(self.source, self.program));
            let line = byte_offset_to_line(self.source, site.span.0 as usize);
            site.suppressed = rules
                .iter()
                .all(|rule| covering_host_directive(found, rule, Some(line)).is_some());
        }
    }
}
