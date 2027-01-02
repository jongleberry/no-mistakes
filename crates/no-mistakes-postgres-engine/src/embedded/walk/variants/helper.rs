use super::super::ScopeVisitor;
use super::{expression, Recovered, ValueKind};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

/// The outer Option distinguishes ordinary calls from a known parameter
/// helper that must fail closed instead of falling back to call-span origins.
pub(super) fn recover(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    depth: u8,
    constraints: &[(u64, u32)],
) -> Option<Option<Vec<Recovered>>> {
    let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if let Some((receiver, hole)) = super::super::imported::builder_statement(visitor, call) {
        // Let the prepared projection verify the callee returns this builder.
        // The hole follows each prefix and precedes any fluent suffix.
        return Some(
            visitor
                .appended_hole_variants(&receiver, &hole, call.span.start)
                .map(|values| super::state::on_path(values, constraints)),
        );
    }
    let builder = visitor.functions.parameter_builder(name.name.as_str())?;
    Some((|| {
        if visitor.shadowed_locally(name.name.as_str()) {
            return None;
        }
        let argument = builder.checked_argument(call)?;
        match unwrap_ts_wrappers(argument) {
            Expression::Identifier(name) => {
                let binding = visitor.lookup(name.name.as_str())?;
                // A finite choice of SQL prefixes has no single SQL text.
                if !builder.has_guards()
                    && (!binding.sql_builder
                        || binding.kind == crate::embedded::EmbeddedSqlKind::Dynamic)
                {
                    return None;
                }
            }
            Expression::TaggedTemplateExpression(_) => {}
            _ => return None,
        }
        let mut versions = expression::recover(visitor, argument, depth, constraints)?;
        if !versions
            .iter()
            .all(|value| value.value == ValueKind::Sql && value.fragment)
        {
            return None;
        }
        for fragment in builder.fragments_for(call, visitor)?.iter() {
            let mut suffix = Recovered {
                value: ValueKind::Sql,
                sql: fragment.sql.clone(),
                line: fragment.line,
                origins: fragment.origins.clone(),
                invocations: Default::default(),
                positions: fragment.positions.clone(),
                fragment: true,
                enumerated: false,
                closed_domain: false,
                type_annotation: false,
                choices: Vec::new(),
                append_sites: vec![fragment.append_site],
                first_append_offset: Some(0),
                append_decisions: Vec::new(),
                decision_offs: Vec::new(),
                lookup: Default::default(),
                variants_truncated: false,
            };
            suffix.invocations.record(suffix.sql.len(), call.span.start);
            // A prepared suffix has no branch choices, so appending it to
            // each already-capped SQL version cannot increase the count.
            for version in &mut versions {
                version.append_sql(&suffix);
                let boundary = version.first_append_offset;
                visitor.mark_append(std::slice::from_mut(version), fragment.append_site);
                version.first_append_offset = boundary;
            }
        }
        Some(versions)
    })())
}
