use super::{Recovered, ScopeVisitor, ValueKind};
use crate::embedded::{source_positions, tags};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::TemplateElement;

/// The static text of one template quasi as a SQL fragment with exact origins.
pub(super) fn quasi(visitor: &ScopeVisitor<'_>, quasi: &TemplateElement<'_>) -> Recovered {
    let line = byte_offset_to_line(visitor.source, quasi.span.start as usize);
    let raw = &visitor.source[quasi.span.start as usize..quasi.span.end as usize];
    let decoded = tags::quasi_text(quasi, false);
    Recovered {
        invocations: Default::default(),
        value: ValueKind::Sql,
        sql: decoded.to_string(),
        origins: source_positions::origins::piece(
            raw,
            &decoded,
            quasi.span.start,
            quasi.value.cooked.is_none(),
        ),
        line,
        positions: source_positions::piece(raw, &decoded, line, quasi.value.cooked.is_none()),
        fragment: true,
        choices: Vec::new(),
        append_sites: Vec::new(),
        first_append_offset: None,
        append_decisions: Vec::new(),
        decision_offs: Vec::new(),
        lookup: Default::default(),
        variants_truncated: false,
        enumerated: false,
        closed_domain: false,
        type_annotation: false,
    }
}

pub(super) fn member(
    visitor: &ScopeVisitor<'_>,
    arm: Option<&oxc_span::Span>,
    start: u32,
    value: &str,
) -> Recovered {
    let at = arm.map_or(start, |span| span.start + 1);
    let line = byte_offset_to_line(visitor.source, at as usize);
    let mut fragment = Recovered::empty(line);
    if let Some(span) = arm {
        let raw = &visitor.source[at as usize..span.end as usize - 1];
        fragment.origins = source_positions::origins::piece(raw, value, at, false);
        fragment.positions = source_positions::piece(raw, value, line, false);
    } else {
        fragment.origins = vec![at; value.len()];
    }
    fragment
}
