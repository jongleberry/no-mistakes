//! Keep the identity of a class or object separate from its property names.
use super::{key_name, ClassFields, Field, Fields, Source};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Class, Expression, ObjectPropertyKind, VariableDeclarator};
use oxc_span::GetSpan;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub(crate) struct Owners {
    pub indices: FxHashMap<u32, usize>,
    pub mutable: no_mistakes_ts_facts::fx::FxHashSet<u32>,
    /// Mutable destructuring has no initializer in ObjectBindings. Remember
    /// its source for evidence only, never to infer a stable field identity.
    pub mutable_patterns: FxHashMap<u32, Option<String>>,
    writes: FxHashMap<String, Vec<Option<ReferenceId>>>,
}

impl Owners {
    pub(super) fn write(&mut self, object: &Expression<'_>) {
        use no_mistakes_ts_facts::ast::namespace_path::receiver;
        match object.get_inner_expression() {
            Expression::Identifier(id) => self.record(id),
            value => {
                if let Some((name, _, members)) = receiver(value) {
                    self.writes
                        .entry(format!("{name}.{members}"))
                        .or_default()
                        .push(None);
                }
            }
        }
    }

    pub(super) fn record(&mut self, id: &oxc_ast::ast::IdentifierReference<'_>) {
        self.writes
            .entry(id.name.to_string())
            .or_default()
            .push(id.reference_id.get());
    }

    pub fn written(
        &self,
        name: &str,
        symbol: Option<SymbolId>,
        scope: Option<&oxc_semantic::Scoping>,
    ) -> bool {
        self.writes.get(name).is_some_and(|writes| {
            writes
                .iter()
                .any(|reference| match (scope, reference, symbol) {
                    (Some(scope), Some(reference), Some(symbol)) => {
                        scope.get_reference(*reference).symbol_id() == Some(symbol)
                    }
                    _ => true,
                })
        })
    }
}

impl<'a> ClassFields<'a> {
    pub(super) fn class_owner(&mut self, class: &Class<'_>) {
        self.owners
            .indices
            .insert(class.span.start, self.classes.len());
        if let Some(id) = &class.id {
            self.owners
                .indices
                .insert(id.span.start, self.classes.len());
        }
    }

    pub(super) fn object(
        &mut self,
        decl: &'a VariableDeclarator<'a>,
        kind: oxc_ast::ast::VariableDeclarationKind,
    ) {
        if kind != oxc_ast::ast::VariableDeclarationKind::Const
            && matches!(decl.id, oxc_ast::ast::BindingPattern::ObjectPattern(_))
        {
            let source = decl.init.as_ref().map(Expression::get_inner_expression);
            let root = match source {
                Some(Expression::CallExpression(call)) => Some(&call.callee),
                Some(Expression::NewExpression(new)) => Some(&new.callee),
                value => value,
            };
            let name = root.and_then(|value| match value.get_inner_expression() {
                Expression::Identifier(id) => Some(id.name.to_string()),
                other => no_mistakes_ts_facts::ast::namespace_path::receiver(other)
                    .map(|(name, _, _)| name.to_owned()),
            });
            for id in decl.id.get_binding_identifiers() {
                self.owners
                    .mutable_patterns
                    .insert(id.span.start, name.clone());
            }
        }
        if kind != oxc_ast::ast::VariableDeclarationKind::Const
            && matches!(
                decl.init.as_ref().map(Expression::get_inner_expression),
                Some(Expression::NewExpression(_) | Expression::ObjectExpression(_))
            )
        {
            self.owners.mutable.insert(decl.span.end.saturating_sub(1));
        }
        let Some(Expression::ObjectExpression(object)) =
            decl.init.as_ref().map(Expression::get_inner_expression)
        else {
            return;
        };
        let constructs = object.properties.iter().any(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(p) => {
                matches!(p.value.get_inner_expression(), Expression::NewExpression(_))
            }
            _ => false,
        });
        if !constructs {
            return;
        }
        let mut fields = Fields::new();
        for prop in &object.properties {
            // A spread or an unknown key can replace any earlier property.
            // Only explicit definitions after it can prove a field's value.
            let ObjectPropertyKind::ObjectProperty(p) = prop else {
                fields.clear();
                continue;
            };
            let Some(name) = key_name(&p.key) else {
                fields.clear();
                continue;
            };
            fields.insert(
                name,
                Field {
                    start: p.key.span().start,
                    annotation: None,
                    sources: vec![Source {
                        value: Some(&p.value),
                        direct: true,
                    }],
                },
            );
        }
        if fields.is_empty() {
            // An unindexed literal is an uncertain owner at every read.
            return;
        }
        self.owners
            .indices
            .insert(object.span.start, self.classes.len());
        self.classes.push(fields);
    }
}

impl<'a> Field<'a> {
    pub(super) fn direct_value(&self) -> Option<&'a Expression<'a>> {
        let [source] = self.sources.as_slice() else {
            return None;
        };
        source.direct.then_some(source.value).flatten()
    }
}
