use super::{unwrap_ts_wrappers, BindingPattern, Expression, Statement, Uses};

impl Uses {
    // `const { a, b } = found` reads fields and keeps no alias, but each bound
    // name must then be read only inside a template, like the found row itself.
    pub(super) fn destructured_finds(&mut self, stmts: &[Statement<'_>], found: usize) {
        let finds: Vec<_> = self.elements[found..].to_vec();
        for stmt in stmts {
            let Statement::VariableDeclaration(decl) = stmt else {
                continue;
            };
            for d in &decl.declarations {
                let (BindingPattern::ObjectPattern(p), Some(Expression::Identifier(init))) =
                    (&d.id, d.init.as_ref().map(unwrap_ts_wrappers))
                else {
                    continue;
                };
                let Some((_, start, end, array)) =
                    finds.iter().find(|(name, ..)| name == init.name.as_str())
                else {
                    continue;
                };
                let names: Option<Vec<_>> = p
                    .properties
                    .iter()
                    .map(|prop| match &prop.value {
                        BindingPattern::BindingIdentifier(id) if !prop.key.is_computed() => {
                            Some(id.name.to_string())
                        }
                        _ => None,
                    })
                    .collect();
                if let (Some(names), None) = (names, &p.rest) {
                    self.field_reads.insert(init.span.start);
                    for name in names {
                        self.elements.push((name, *start, *end, array.clone()));
                    }
                }
            }
        }
    }
}
