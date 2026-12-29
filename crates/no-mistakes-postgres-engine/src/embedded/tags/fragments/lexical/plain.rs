//! Resolve lexical names only after the collector has built binding identities.
use super::{is_plain_literal, unwrap_ts_wrappers, Expression, FragmentBindings, Source};
use oxc_ast::ast::{BinaryOperator, BindingPattern, Function, Statement};

impl Source {
    pub(in crate::embedded) fn of(expr: &Expression<'_>) -> Self {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => Self::Name(id.span.start, id.name.to_string()),
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::Addition => {
                Self::Sum(Box::new([Self::of(&b.left), Self::of(&b.right)]))
            }
            Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::BinaryExpression(_)
            | Expression::UnaryExpression(_)
            | Expression::UpdateExpression(_) => Self::Plain,
            Expression::ConditionalExpression(c) => {
                Self::Choice(Box::new([Self::of(&c.consequent), Self::of(&c.alternate)]))
            }
            Expression::LogicalExpression(c) => {
                Self::Choice(Box::new([Self::of(&c.left), Self::of(&c.right)]))
            }
            Expression::AwaitExpression(wait) => Self::of(&wait.argument),
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(id) => Self::Call(id.span.start, id.name.to_string()),
                _ => Self::Unknown,
            },
            Expression::NewExpression(new) => match unwrap_ts_wrappers(&new.callee) {
                Expression::Identifier(id) if id.name == "Date" => Self::Global(id.span.start),
                _ => Self::Unknown,
            },
            Expression::StaticMemberExpression(m) if m.property.name == "length" => {
                match unwrap_ts_wrappers(&m.object) {
                    Expression::ArrayExpression(_) | Expression::StringLiteral(_) => Self::Plain,
                    Expression::Identifier(id) => Self::Length(id.span.start),
                    _ => Self::Unknown,
                }
            }
            value if is_plain_literal(value) => Self::Plain,
            _ => Self::Unknown,
        }
    }

    pub(in crate::embedded::tags::fragments) fn plain(&self, facts: &FragmentBindings) -> bool {
        self.plain_with(facts, &[], &[])
    }

    pub(super) fn plain_with(
        &self,
        facts: &FragmentBindings,
        params: &[Option<u32>],
        args: &[Source],
    ) -> bool {
        match self {
            Self::Plain => true,
            Self::Global(at) => !facts.offsets.contains_key(at),
            Self::Name(at, name) => {
                facts.plain_writes.contains(&facts.binding(name, *at))
                    || name == "undefined" && !facts.offsets.contains_key(at)
            }
            Self::Call(at, name) => match facts.offsets.get(at) {
                Some(id) => {
                    facts.scalar_helpers.contains(id)
                        && !facts.opaque.contains(&(false, facts.declaration(*at)))
                }
                None => matches!(
                    name.as_str(),
                    "Number" | "String" | "Boolean" | "BigInt" | "Date"
                ),
            },
            Self::Length(at) => facts
                .offsets
                .get(at)
                .is_some_and(|id| facts.arrays.contains(id)),
            Self::Choice(values) => values.iter().all(|v| v.plain_with(facts, params, args)),
            // Addition may compose SQL. Preserve evidence for either operand,
            // while allowing ordinary arithmetic on a numeric input.
            Self::Sum(values) => values.iter().all(|v| match v {
                Self::Name(at, name) => {
                    let binding = facts.binding(name, *at);
                    if let Some(actual) = params
                        .iter()
                        .position(|p| p.is_some_and(|id| facts.declaration(id) == binding))
                        .and_then(|index| args.get(index))
                    {
                        return actual.arithmetic_operand(facts);
                    }
                    v.arithmetic_operand(facts)
                }
                _ => v.plain_with(facts, params, args),
            }),
            Self::Unknown | Self::Spread => false,
        }
    }

    fn arithmetic_operand(&self, facts: &FragmentBindings) -> bool {
        if let Self::Name(at, name) = self {
            let binding = facts.binding(name, *at);
            !facts.imported.contains(&binding) && !facts.keys.contains(&(false, binding))
        } else {
            self.plain(facts)
        }
    }
}

impl FragmentBindings {
    pub(in crate::embedded::tags::fragments) fn note_helper(&mut self, f: &Function<'_>) {
        let (Some(id), Some(body)) = (&f.id, &f.body) else {
            return;
        };
        let Some((Statement::ReturnStatement(ret), prefix)) = body.statements.split_last() else {
            return;
        };
        // An untagged template always produces a string. Earlier declarations
        // may compute its parts but cannot return an alternative value.
        if !f.generator
            && !f.r#async
            && prefix
                .iter()
                .all(|s| matches!(s, Statement::VariableDeclaration(_)))
            && matches!(
                ret.argument.as_ref().map(unwrap_ts_wrappers),
                Some(Expression::TemplateLiteral(_))
            )
        {
            self.template_helpers.insert(id.span.start);
        }
        if prefix.is_empty()
            && !f.generator
            && ret
                .argument
                .as_ref()
                .is_some_and(|v| Source::of(v).plain(self))
        {
            self.scalar_helpers.insert(id.span.start);
        }
    }

    pub(super) fn note_constant(&mut self, pattern: &BindingPattern<'_>, init: &Expression<'_>) {
        let BindingPattern::BindingIdentifier(id) = pattern else {
            return;
        };
        let binding = self.declaration(id.span.start);
        // Helper lowering uses its own, narrower literal domain.
        if is_plain_literal(init) {
            self.plain.insert(binding.clone());
        }
        if Source::of(init).plain(self) {
            self.plain_writes.insert(binding);
        }
        if matches!(unwrap_ts_wrappers(init), Expression::ArrayExpression(_)) {
            self.arrays.insert(id.span.start);
        }
        if let Expression::ArrowFunctionExpression(arrow) = unwrap_ts_wrappers(init) {
            if arrow
                .body
                .as_expression()
                .is_some_and(|v| Source::of(v).plain(self))
            {
                self.scalar_helpers.insert(id.span.start);
            }
        }
    }
}
