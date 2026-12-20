use super::{
    finish::Element, unwrap_ts_wrappers, BindingPattern, Expression, IdentifierReference,
    Statement, Uses,
};
use oxc_ast::ast::VariableDeclaration;

/// Every `const` or `let` declaration in the blocks, branches and loop bodies nested in
/// a statement. A `var` is scoped to its function, so its alias can outlive the
/// block and is not collected. A nested function is an expression, so it is not
/// entered: its own statement list is visited alone.
fn declarations<'s, 'a>(stmt: &'s Statement<'a>, out: &mut Vec<&'s VariableDeclaration<'a>>) {
    match stmt {
        Statement::VariableDeclaration(decl)
            if decl.kind.is_const() || decl.kind == oxc_ast::ast::VariableDeclarationKind::Let =>
        {
            out.push(decl);
        }
        Statement::BlockStatement(block) => {
            block.body.iter().for_each(|inner| declarations(inner, out));
        }
        Statement::IfStatement(branch) => {
            declarations(&branch.consequent, out);
            if let Some(alternate) = &branch.alternate {
                declarations(alternate, out);
            }
        }
        Statement::ForStatement(s) => declarations(&s.body, out),
        Statement::ForInStatement(s) => declarations(&s.body, out),
        Statement::ForOfStatement(s) => declarations(&s.body, out),
        Statement::WhileStatement(s) => declarations(&s.body, out),
        Statement::DoWhileStatement(s) => declarations(&s.body, out),
        Statement::LabeledStatement(s) => declarations(&s.body, out),
        Statement::TryStatement(attempt) => {
            let handler = attempt.handler.iter().flat_map(|h| h.body.body.iter());
            let finalizer = attempt.finalizer.iter().flat_map(|f| f.body.iter());
            attempt
                .block
                .body
                .iter()
                .chain(handler)
                .chain(finalizer)
                .for_each(|inner| declarations(inner, out));
        }
        Statement::SwitchStatement(switch) => {
            for case in &switch.cases {
                case.consequent
                    .iter()
                    .for_each(|inner| declarations(inner, out));
            }
        }
        _ => {}
    }
}

impl Uses {
    // `const { a, b } = found` reads fields and keeps no alias, but each bound
    // name must then be read only inside a template, like the found row itself.
    // The destructuring may sit in a block nested after the guard.
    pub(super) fn destructured_finds(&mut self, stmts: &[Statement<'_>], found: usize) {
        let finds: Vec<_> = self.elements[found..].to_vec();
        if finds.is_empty() {
            return;
        }
        let mut decls: Vec<&VariableDeclaration<'_>> = Vec::new();
        for stmt in stmts {
            // A declaration in the list that holds the find keeps its old rule.
            match stmt {
                Statement::VariableDeclaration(decl) => decls.push(decl),
                _ => declarations(stmt, &mut decls),
            }
        }
        for decl in decls {
            for d in &decl.declarations {
                let (BindingPattern::ObjectPattern(p), Some(Expression::Identifier(init))) =
                    (&d.id, d.init.as_ref().map(unwrap_ts_wrappers))
                else {
                    continue;
                };
                let Some(elem) = finds.iter().find(|e| e.name == init.name.as_str()) else {
                    continue;
                };
                let names: Option<Vec<_>> = p
                    .properties
                    .iter()
                    .map(|prop| match &prop.value {
                        BindingPattern::BindingIdentifier(id) if !prop.key.is_computed() => {
                            let field = super::super::cooked_property_key_name(&prop.key)?;
                            Some((id.name.to_string(), field.into_owned()))
                        }
                        _ => None,
                    })
                    .collect();
                if let (Some(names), None) = (names, &p.rest) {
                    self.field_reads.insert(init.span.start);
                    for (name, field) in names {
                        self.elements.push(Element {
                            name,
                            start: elem.start,
                            end: elem.end,
                            array: elem.array.clone(),
                            field: Some(field),
                        });
                    }
                }
            }
        }
    }
}

// Exclude defaults, computed keys and rest patterns from plain field reads.
pub(in crate::embedded::walk::closed_values::domains) fn destructured_row<'a>(
    d: &'a super::super::VariableDeclarator<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    let BindingPattern::ObjectPattern(pattern) = &d.id else {
        return None;
    };
    if pattern.rest.is_some()
        || pattern.properties.iter().any(|p| {
            p.key.is_computed() || !matches!(p.value, BindingPattern::BindingIdentifier(_))
        })
    {
        return None;
    }
    match unwrap_ts_wrappers(d.init.as_ref()?) {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}

impl Uses {
    pub(super) fn indexed_choice(
        &mut self,
        init: Option<&Expression<'_>>,
        id: &oxc_ast::ast::BindingIdentifier<'_>,
        stmts: &[Statement<'_>],
    ) {
        use oxc_span::GetSpan;
        let Some(Expression::ConditionalExpression(c)) = init.map(unwrap_ts_wrappers) else {
            return;
        };
        if let Some((xs, spans, _)) = super::find::choice::elements(c) {
            self.safe.extend(spans);
            self.elements.push(Element {
                name: id.name.to_string(),
                start: stmts[0].span().start,
                end: stmts[stmts.len() - 1].span().end,
                array: xs.to_string(),
                field: None,
            });
        }
    }
}
