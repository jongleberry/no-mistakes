use super::{
    unwrap_ts_wrappers, BinaryOperator, BindingPattern, CallExpression, Domain, Expression,
    ScopeVisitor, Statement, UnaryOperator, VariableDeclarator,
};
pub(super) fn shape<'a, 'b>(c: &'a CallExpression<'b>) -> Option<(u32, &'a str, &'a str)> {
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&c.callee) else {
        return None;
    };
    if m.optional || c.optional || m.property.name != "find" {
        return None;
    }
    let [arg] = c.arguments.as_slice() else {
        return None;
    };
    let Expression::ArrowFunctionExpression(f) = arg.as_expression()? else {
        return None;
    };
    let [param] = f.params.items.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &param.pattern else {
        return None;
    };
    let Expression::BinaryExpression(b) = unwrap_ts_wrappers(f.body.as_expression()?) else {
        return None;
    };
    let Expression::StaticMemberExpression(field) = unwrap_ts_wrappers(&b.left) else {
        return None;
    };
    let Expression::Identifier(obj) = unwrap_ts_wrappers(&field.object) else {
        return None;
    };
    if f.r#async
        || obj.name != id.name
        || b.operator != BinaryOperator::StrictEquality
        || !matches!(
            b.right,
            Expression::Identifier(_) | Expression::StringLiteral(_)
        )
    {
        return None;
    }
    let Expression::Identifier(xs) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    Some((
        xs.span.start,
        xs.name.as_str(),
        field.property.name.as_str(),
    ))
}

pub(super) fn guard(first: &Statement<'_>, second: &Statement<'_>) -> Option<(u32, u32)> {
    let Statement::VariableDeclaration(decl) = first else {
        return None;
    };
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return None;
    };
    let Statement::IfStatement(test) = second else {
        return None;
    };
    let Expression::UnaryExpression(u) = unwrap_ts_wrappers(&test.test) else {
        return None;
    };
    let Expression::Identifier(check) = unwrap_ts_wrappers(&u.argument) else {
        return None;
    };
    if u.operator != UnaryOperator::LogicalNot || id.name != check.name || test.alternate.is_some()
    {
        return None;
    }
    let exit = match &test.consequent {
        Statement::BlockStatement(b) => b.body.first()?,
        s => s,
    };
    matches!(
        exit,
        Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::ContinueStatement(_)
    )
    .then_some((id.span.start, test.span.end))
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn bind_domain_local(&mut self, d: &VariableDeclarator<'_>) {
        if !self.declaring_const {
            return;
        }
        let BindingPattern::BindingIdentifier(id) = &d.id else {
            return;
        };
        if let Some(ty) = &d.type_annotation {
            self.bind_typed(id, &ty.type_annotation);
            return;
        }
        let Some(Expression::CallExpression(c)) = d.init.as_ref().map(unwrap_ts_wrappers) else {
            return;
        };
        let Some((_, xs, field)) = shape(c) else {
            return;
        };
        let Some(&after) = self.domains().guards.get(&id.span.start) else {
            self.missing_domain(
                id.name.as_str(),
                format!(
                    "{}.find may return undefined before {} is used",
                    xs, id.name
                ),
            );
            return;
        };
        let Some(rows) = self.array_rows(xs) else {
            return;
        };
        if rows.items.iter().all(|row| row.contains_key(field)) {
            self.domain_bind(
                id.name.as_str(),
                Domain {
                    id: id.span.start,
                    rows,
                    field: None,
                    typed: false,
                    after,
                },
            );
        }
    }
}
