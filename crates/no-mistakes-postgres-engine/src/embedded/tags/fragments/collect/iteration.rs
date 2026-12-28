use super::{unwrap_ts_wrappers, BindingPattern, Collector, Expression, Read};
use oxc_ast::ast::{ForOfStatement, ForStatementLeft};

impl Collector<'_> {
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

    // A loop binding has no call where a parameter can be specialized.
    // Seed the existing write links so uncertainty follows the element
    // aliases, while the property projection still protects siblings.
    pub(super) fn note_iteration_writes(&mut self) {
        use super::super::Source;
        for (target, _, value) in &self.writes {
            if !self.iterations.contains(target) {
                continue;
            }
            let Some(source) = value else { continue };
            match self.bindings.sources.get(source) {
                Some(Source::Plain) => continue,
                Some(Source::Name(at, name))
                    if self
                        .bindings
                        .plain
                        .contains(&self.bindings.binding(name, *at)) =>
                {
                    continue
                }
                _ => {}
            }
            self.bindings.keys.insert((false, source.clone()));
        }
    }
}
