use super::QueueVisitor;
use crate::extract_helpers::is_queue_package;
use crate::extract_model::ProducerBinding;
use crate::namespace_lookup::NamespaceLookup;
use no_mistakes_ts_facts::ast::namespace_path::{COMPUTED, SEPARATOR};
use oxc_ast::ast::{Expression, Program};
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(super) fn required_constructor(&self, expr: &Expression<'_>, class: &str) -> bool {
        self.requires
            .resolve(expr)
            .is_some_and(|(source, name)| is_queue_package(&source) && name == class)
    }

    pub(crate) fn required_receiver(
        &mut self,
        expr: &Expression<'_>,
        (source, name): (String, String),
        policy_site: Option<u32>,
    ) -> Option<ProducerBinding> {
        if name == "*" {
            return None;
        }
        if let Some((prefix, suffix)) = name.split_once(COMPUTED) {
            if let Some(at) = policy_site {
                let prefix = prefix.trim_end_matches(SEPARATOR);
                self.facts.forwarding.namespace_calls.push((
                    crate::source::line_number(self.source, at),
                    source,
                    if !prefix.is_empty() {
                        NamespaceLookup::Named(prefix.to_owned())
                    } else {
                        NamespaceLookup::computed(suffix.is_empty())
                    },
                ));
            }
            return None;
        }
        // Keep bindings with identical spellings in different scopes distinct.
        let key = format!("require:{}", expr.span().start);
        self.facts
            .string_imports
            .insert(key.clone(), (source, name));
        Some(ProducerBinding::Named(key))
    }

    pub(crate) fn publish_commonjs(&mut self, program: &Program<'a>) {
        let Some(scope) = self.scoping else { return };
        for (exported, value) in no_mistakes_ts_facts::commonjs::exports(program, scope) {
            if let Some((source, imported)) = self.requires.resolve(value) {
                if imported == "*" {
                    if exported == "*" {
                        self.facts.star_exports.push(source);
                    } else {
                        self.facts
                            .forwarding
                            .namespace_exports
                            .insert(exported, source);
                    }
                } else if exported != "*" {
                    self.facts
                        .reexports
                        .push((exported.clone(), exported.clone()));
                    self.facts.export_from.insert(exported, (source, imported));
                }
            } else if exported != "*" {
                match value {
                    Expression::Identifier(id) => {
                        if crate::extract_job_id::referenced_symbol(self, id)
                            .is_some_and(|symbol| !scope.symbol_is_mutated(symbol))
                        {
                            self.facts.reexports.push((exported, id.name.to_string()));
                        }
                    }
                    Expression::NewExpression(_) => {
                        self.facts.exported_values.insert(exported.clone());
                        self.inline_queue(&exported, &exported, value);
                    }
                    _ => {}
                }
            }
        }
    }
}
