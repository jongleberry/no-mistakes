use super::*;
use oxc_span::GetSpan;

impl ImportCollector {
    pub(in super::super) fn note_sql_append_reads(&mut self, call: &CallExpression<'_>) {
        if !self.collect_value_flow || call.optional {
            return;
        }
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        if member.property.name != "append" || !self.fresh_default_sql_builder(&member.object) {
            return;
        }
        for argument in &call.arguments {
            let Some(expression) = argument
                .as_expression()
                .map(crate::syntax_helpers::unwrap_ts_wrappers)
            else {
                continue;
            };
            let Expression::Identifier(identifier) = expression else {
                continue;
            };
            if self.default_sql_builder(expression) {
                self.closed_registry_reads.insert(identifier.span.start);
            }
        }
    }

    fn fresh_default_sql_builder(&self, expression: &Expression<'_>) -> bool {
        match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::TaggedTemplateExpression(tagged) => {
                self.default_sql_tag(&self.value_expression(&tagged.tag))
            }
            Expression::CallExpression(call) if !call.optional => {
                matches!(&call.callee, Expression::StaticMemberExpression(member)
                    if member.property.name == "append" && self.fresh_default_sql_builder(&member.object))
            }
            _ => false,
        }
    }

    pub(in super::super) fn default_sql_builder(&self, expression: &Expression<'_>) -> bool {
        match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::TaggedTemplateExpression(tagged) => {
                self.default_sql_tag(&self.value_expression(&tagged.tag))
            }
            Expression::CallExpression(call) if !call.optional => {
                matches!(&call.callee, Expression::StaticMemberExpression(member)
                    if member.property.name == "append" && self.default_sql_builder(&member.object))
            }
            Expression::Identifier(_) => self.default_sql_value(
                &self.value_expression(expression),
                &mut FxHashSet::default(),
            ),
            _ => false,
        }
    }

    fn default_sql_value(
        &self,
        value: &ValueExpression,
        active: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        match value {
            ValueExpression::Named {
                name,
                scope,
                offset,
                ..
            } => {
                let Some(binding) = self.value_flow.bindings.iter().rev().find(|binding| {
                    binding.name == *name
                        && Some(binding.scope) == *scope
                        && binding.declared_at <= *offset
                }) else {
                    return false;
                };
                binding.immutable
                    && binding.invalidated_at.is_none()
                    && active.insert((binding.scope, binding.name.clone(), binding.declared_at))
                    && self.default_sql_value(&binding.value, active)
            }
            ValueExpression::Call(start, end) => self
                .value_flow
                .calls
                .iter()
                .find(|call| (call.offset, call.end) == (*start, *end))
                .is_some_and(|call| {
                    if self
                        .value_flow
                        .tagged_templates
                        .contains_key(&(*start, *end))
                    {
                        self.default_sql_tag(&call.callee)
                    } else {
                        matches!(&call.callee, ValueExpression::Member(base, method)
                        if method == "append" && self.default_sql_value(base, active))
                    }
                }),
            _ => false,
        }
    }

    fn default_sql_tag(&self, tag: &ValueExpression) -> bool {
        let ValueExpression::Named { name, scope, .. } = tag else {
            return false;
        };
        self.default_sql_tag_binding(name, *scope)
    }

    pub(in crate::extract) fn bounded_sql_tag_binding(
        &self,
        name: &str,
        scope: Option<usize>,
    ) -> bool {
        scope
            .and_then(|scope| self.bounded_domains.sql_tag_aliases.get(&scope))
            .is_some_and(|aliases| aliases.contains(name))
            || (self.sql_tag_binding_visible(name, scope)
                && (self.bounded_domains.sql_tags.contains(name)
                    || self.default_sql_tag_import(name)))
    }

    pub(in crate::extract) fn record_bounded_sql_tag_alias(
        &mut self,
        alias: &str,
        init: &Expression<'_>,
    ) {
        let Expression::Identifier(tag) = crate::syntax_helpers::unwrap_ts_wrappers(init) else {
            return;
        };
        let name = tag.name.as_str();
        if self.bounded_sql_tag_binding(name, self.callee_binding_scope(name)) {
            self.bounded_domains
                .sql_tag_aliases
                .entry(self.current_lexical_scope_id())
                .or_default()
                .insert(alias.to_string());
        }
    }

    fn default_sql_tag_binding(&self, name: &str, scope: Option<usize>) -> bool {
        self.sql_tag_binding_visible(name, scope) && self.default_sql_tag_import(name)
    }

    fn sql_tag_binding_visible(&self, name: &str, scope: Option<usize>) -> bool {
        !scope.is_some_and(|scope| scope != 0)
            && !self
                .value_binding_indexes
                .get(&scope.unwrap_or(0))
                .is_some_and(|bindings| bindings.contains_key(name))
    }

    fn default_sql_tag_import(&self, name: &str) -> bool {
        self.call_import_bindings.iter().any(|import| {
            !import.is_type_only
                && import.local == name
                && import.specifier == "sql-template-strings"
                && match import.kind {
                    ImportedBindingKind::Default => true,
                    ImportedBindingKind::Named => {
                        matches!(import.imported.as_str(), "default" | "SQL")
                    }
                    ImportedBindingKind::Namespace => false,
                }
        })
    }

    pub(in super::super) fn sql_append_member_read(&self, object: &Expression<'_>) -> bool {
        self.closed_registry_call_callee == Some(object.span().start)
            && self.default_sql_builder(object)
    }
}
