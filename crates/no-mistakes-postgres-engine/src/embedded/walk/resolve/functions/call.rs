use super::super::compose::tag_shadowed;
use super::SqlTagNames;
use super::{
    unwrap_ts_wrappers, CallExpression, Expression, LocalFunctions, ScopeVisitor, TemplateHelper,
};
use crate::embedded::placeholders::INTERNAL_PLACEHOLDER;
use crate::embedded::tags::fragments::given_to;

impl LocalFunctions {
    pub(crate) fn get_call_recovered(
        &self,
        call: &CallExpression<'_>,
        name: &str,
        visitor: &ScopeVisitor<'_>,
    ) -> Option<super::provenance::RecoveredSql> {
        if let Some(builder) = self.parameter_builders.get(name) {
            let Some((sql, positions, line)) = self.call_positions(call, name, visitor) else {
                // Guarded calls used to go through the lowered program. Keep its
                // argument semantics when the static summary cannot prove them.
                return (builder.has_guards() && self.has_program(name))
                    .then(|| super::super::super::imported::run_call(visitor, call, name))?;
            };
            return Some(super::provenance::RecoveredSql {
                invocations: Default::default(),
                origins: vec![call.span.start; sql.len()],
                sql,
                line,
                positions,
            });
        }
        if let Some(recovered) = self.resolved.get(name) {
            let mut shadowed = |tag: &str| tag_shadowed(tag, visitor);
            let hides_import = recovered.sql.contains(INTERNAL_PLACEHOLDER)
                && super::super::super::imported::has_imported_arg(visitor, call);
            if hides_import
                || hides_fragment(recovered, call, &mut shadowed, self.imported_sql_tags())
            {
                return super::super::super::imported::run_call(visitor, call, name);
            }
            return Some(recovered.clone());
        }
        if let Some(template) = self.templates.get(name) {
            return apply_template(template, call, visitor.source);
        }
        super::super::super::imported::recover_call(visitor, call, name)
    }
}

/// Whether `text`, a helper's fixed text, leaves out a fragment that this call
/// hands over. It has a placeholder for each interpolated value, but a tag that
/// does not bind every value writes a fragment into the text.
pub(super) fn hides_fragment(
    text: &super::provenance::RecoveredSql,
    call: &CallExpression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    text.sql.contains(INTERNAL_PLACEHOLDER) && given_to(call, is_shadowed, tags)
}

/// Splices a call's string arguments into a template helper.
///
/// A quoted string and a no-substitution template both count. A template with
/// substitutions does not, matching the imported-helper rule.
pub(super) fn apply_template(
    template: &TemplateHelper,
    call: &CallExpression<'_>,
    source: &str,
) -> Option<super::provenance::RecoveredSql> {
    use crate::embedded::helpers::split::Marker;
    use crate::embedded::helpers::template::Spliced;
    use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
    // An optional call is wrapped in a `ChainExpression`, so it never reaches here.
    let literals = call
        .arguments
        .iter()
        .map(|argument| {
            let (text, start) = literal_argument(argument.as_expression()?)?;
            Some(Spliced {
                text,
                at: Some(Marker {
                    line: byte_offset_to_line(source, start as usize),
                    path: None,
                    origin: start + 1,
                }),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    template.apply(&literals)
}

fn literal_argument<'a>(
    expression: &'a Expression<'a>,
) -> Option<(std::borrow::Cow<'a, str>, u32)> {
    match unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(literal) => Some((
            no_mistakes_ts_facts::ast::js_literal(literal),
            literal.span.start,
        )),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            template.quasis.first()?.value.cooked.as_ref()?;
            Some((
                no_mistakes_ts_facts::ast::template_quasi_text(template.quasis.first()?),
                template.span.start,
            ))
        }
        _ => None,
    }
}
