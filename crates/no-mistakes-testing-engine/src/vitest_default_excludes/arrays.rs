use super::extract::VitestImports;
use super::{spreads, ExcludeArray};
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectProperty};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use rustc_hash::FxHashSet;
use std::borrow::Cow;

pub(super) fn literal_glob<'a>(expression: &'a Expression<'a>) -> Option<Cow<'a, str>> {
    match unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(value) => Some(js_literal(value)),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            let quasi = template.quasis.first()?;
            quasi.value.cooked?;
            Some(template_quasi_text(quasi))
        }
        _ => None,
    }
}

impl<'a> VitestImports<'_, 'a> {
    pub(super) fn exclude_array(
        &self,
        exclude: &'a ObjectProperty<'a>,
        source: &str,
    ) -> Option<ExcludeArray> {
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(&exclude.value) else {
            return None;
        };
        let mut globs = FxHashSet::default();
        let mut spreads_config_defaults = false;
        let mut imports = Vec::new();
        let mut unknown = false;
        let mut var_spread = false;
        let mut has_spread = false;
        for element in &array.elements {
            if let ArrayExpressionElement::SpreadElement(spread) = element {
                has_spread = true;
                if self.default_spread(&spread.argument) {
                    spreads_config_defaults = true;
                    continue;
                }
                match spreads::read(
                    &spread.argument,
                    self,
                    spreads::literal_array,
                    super::copies::safe_array,
                ) {
                    spreads::Spread::Literal(items) => globs.extend(items),
                    spreads::Spread::Imported(import) => imports.push(import),
                    spreads::Spread::Var => var_spread = true,
                    spreads::Spread::Unknown => unknown = true,
                }
            } else if let Some(glob) = element.as_expression().and_then(literal_glob) {
                globs.insert(glob.into_owned());
            } else {
                unknown = true;
            }
        }
        (has_spread || !unknown).then(|| ExcludeArray {
            line: byte_offset_to_line(source, exclude.key.span().start as usize) as usize,
            globs,
            spreads_config_defaults,
            imports,
            unknown,
            uncertain_override: false,
            var_spread,
        })
    }

    pub(super) fn is_import(
        &self,
        binding: &oxc_ast::ast::IdentifierReference<'_>,
        imports: &FxHashSet<SymbolId>,
    ) -> bool {
        binding
            .reference_id
            .get()
            .and_then(|id| self.semantic.scoping().get_reference(id).symbol_id())
            .is_some_and(|symbol| imports.contains(&symbol))
    }

    fn default_spread(&self, expression: &Expression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(expression) else {
            return false;
        };
        !member.optional
            && member.property.name == "exclude"
            && matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(binding)
                if self.is_import(binding, &self.defaults))
    }
}
