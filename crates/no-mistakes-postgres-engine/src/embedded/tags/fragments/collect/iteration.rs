use super::{unwrap_ts_wrappers, BindingPattern, Collector, Expression, Read};
use oxc_ast::ast::{ForOfStatement, ForStatementLeft};

impl Collector<'_, '_> {
    // Iteration copies references, so writes reach every possible element.
    pub(super) fn iteration(&mut self, stmt: &ForOfStatement<'_>) {
        let ForStatementLeft::VariableDeclaration(decl) = &stmt.left else {
            return;
        };
        let Some(BindingPattern::BindingIdentifier(id)) = decl.declarations.first().map(|d| &d.id)
        else {
            return;
        };
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(&stmt.right) else {
            return;
        };
        let target = (false, self.bindings.declaration(id.span.start));
        self.iterations.insert(target.clone());
        for item in &array.elements {
            if let Some(read) = item.as_expression().and_then(Read::of) {
                let source = self.bindings.key(&read);
                self.bindings
                    .aliases
                    .entry(target.clone())
                    .or_default()
                    .push(source);
            }
        }
    }

    // Keep direct and loop writes from imports symbolic until the export
    // is known. Only a loop needs to seed other uncertain sources here,
    // since it has no call where a parameter can be specialized.
    pub(super) fn note_field_writes(&mut self) {
        use super::super::Source;
        for (target, field, value) in &self.writes {
            let Some(source) = value else { continue };
            let facts = &mut self.bindings;
            let value = facts.sources.get(source);
            if let Some(Source::Name(at, name)) = value {
                if field.is_some() && facts.imported.contains(&facts.binding(name, *at)) {
                    facts.field_imports.insert(source.clone(), name.clone());
                    continue;
                }
            }
            if self.iterations.contains(target) && !value.is_some_and(|value| value.plain(facts)) {
                facts.keys.insert((false, source.clone()));
            }
        }
    }
}
