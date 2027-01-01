//! Keep the identity of a class or object separate from its property names.
use super::{key_name, ClassFields, Field, Fields, Source};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Class, Expression, ObjectPropertyKind, VariableDeclarator};
use oxc_span::GetSpan;

#[derive(Default)]
pub(crate) struct Owners {
    pub indices: FxHashMap<u32, usize>,
    pub writes: FxHashSet<String>,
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

    pub(super) fn object(&mut self, decl: &'a VariableDeclarator<'a>) {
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
        self.owners
            .indices
            .insert(object.span.start, self.classes.len());
        self.classes.push(fields);
    }
}
