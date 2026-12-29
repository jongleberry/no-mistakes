//! Track the minimum possible argument index. Literal spreads have a
//! known width until an unknown iterable makes the remaining slots open.
use super::super::Source;
use super::{ArgumentPath, Binding, FragmentBindings, Invocation, Read};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, ArrayExpressionElement, Expression, MemberExpression};

pub(in crate::embedded::tags::fragments) type Arrays<'a> =
    crate::fx::FxHashMap<u32, &'a oxc_ast::ast::ArrayExpression<'a>>;

impl FragmentBindings {
    pub(super) fn arguments(
        &mut self,
        name: Binding,
        args: &[Argument<'_>],
        site: Invocation,
        arrays: &Arrays<'_>,
    ) {
        let mut arg = ArgumentPath::new(name, 0, site);
        for value in args {
            if let Argument::SpreadElement(spread) = value {
                self.spread(&spread.argument, &mut arg, arrays, &mut 256);
            } else if let Some(value) = value.as_expression() {
                self.expose(value, &mut arg);
                arg.index += 1;
            }
        }
    }

    fn spread(
        &mut self,
        expression: &Expression<'_>,
        arg: &mut ArgumentPath,
        arrays: &Arrays<'_>,
        remaining: &mut usize,
    ) {
        // Bound cyclic aliases and repeated expansion of shared arrays.
        if *remaining == 0 {
            arg.open = true;
            return;
        }
        *remaining -= 1;
        let array = match unwrap_ts_wrappers(expression) {
            Expression::ArrayExpression(array) => Some(array.as_ref()),
            Expression::ConditionalExpression(choice) => {
                let mut other = arg.clone();
                self.spread(&choice.consequent, arg, arrays, remaining);
                self.spread(&choice.alternate, &mut other, arrays, remaining);
                arg.open |= other.open || arg.index != other.index;
                arg.index = arg.index.min(other.index);
                return;
            }
            value => Read::of(value)
                .and_then(|r| self.receiver(self.key(&r)))
                .and_then(|key| match key {
                    (false, Binding::Literal(at)) => arrays.get(&at).copied(),
                    _ => None,
                }),
        };
        let Some(array) = array else {
            // A write through an unknown element can affect its collection.
            arg.collection = true;
            arg.open = true;
            self.expose(expression, arg);
            arg.collection = false;
            return;
        };
        for item in &array.elements {
            if let ArrayExpressionElement::SpreadElement(spread) = item {
                self.spread(&spread.argument, arg, arrays, remaining);
            } else {
                if let Some(value) = item.as_expression() {
                    self.expose(value, arg);
                }
                arg.index += 1;
            }
        }
    }

    pub(super) fn array_write(
        &mut self,
        member: &MemberExpression<'_>,
        args: &[Argument<'_>],
        site: Invocation,
    ) {
        let values = match member.static_property_name().and_then(|s| s.as_str()) {
            Some("push" | "unshift") => args,
            Some("splice") => args.get(2..).unwrap_or_default(),
            Some("fill") => &args[..args.len().min(1)],
            _ => return,
        };
        let Some(receiver) = Read::of(member.object()) else {
            return;
        };
        if values.iter().any(|arg| {
            !arg.as_expression()
                .is_some_and(|e| Source::of(e).plain(self))
        }) {
            self.calls.assignments.push((
                self.key(&receiver),
                Invocation {
                    whole: true,
                    ..site
                },
            ));
        }
    }
}
