//! Expand call arguments and array wrappers with the same position rules.
//! After an unknown length the index is a lower bound.
use super::super::Source;
use super::{ArgumentPath, Binding, FragmentBindings, Invocation, Read};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, ArrayExpressionElement, Expression, MemberExpression};
use oxc_span::GetSpan;

pub(in crate::embedded::tags::fragments) type Arrays<'a> =
    crate::fx::FxHashMap<u32, &'a oxc_ast::ast::ArrayExpression<'a>>;

#[derive(Default, Clone, Copy)]
pub(super) struct Position {
    pub index: usize,
    pub open: bool,
}

pub(super) struct Slot<'a> {
    pub pos: Position,
    pub value: &'a Expression<'a>,
    pub collection: bool,
}

#[derive(Default)]
struct Expansion<'a> {
    slots: Vec<Slot<'a>>,
    expanded: usize,
    widened: crate::fx::FxHashMap<u32, usize>,
}

impl<'a> Expansion<'a> {
    fn spread(
        &mut self,
        facts: &FragmentBindings,
        expression: &'a Expression<'a>,
        pos: &mut Position,
        arrays: &Arrays<'a>,
    ) {
        // Stop duplicating shared subtrees, but still visit every source
        // at least once with all remaining positions possible.
        if self.expanded >= 256 {
            pos.open = true;
            let first = self
                .widened
                .entry(expression.span().start)
                .or_insert(usize::MAX);
            if *first <= pos.index {
                return;
            }
            *first = pos.index;
        }
        self.expanded += 1;
        let array = match unwrap_ts_wrappers(expression) {
            Expression::ArrayExpression(array) => Some(array.as_ref()),
            Expression::ConditionalExpression(choice) => {
                let mut other = *pos;
                self.spread(facts, &choice.consequent, pos, arrays);
                self.spread(facts, &choice.alternate, &mut other, arrays);
                pos.open |= other.open || pos.index != other.index;
                pos.index = pos.index.min(other.index);
                return;
            }
            value => Read::of(value)
                .and_then(|r| facts.receiver(facts.key(&r)))
                .and_then(|key| match key {
                    (false, Binding::Literal(at)) => arrays.get(&at).copied(),
                    _ => None,
                }),
        };
        let Some(array) = array else {
            pos.open = true;
            self.slots.push(Slot {
                pos: *pos,
                value: expression,
                collection: true,
            });
            return;
        };
        for item in &array.elements {
            if let ArrayExpressionElement::SpreadElement(spread) = item {
                self.spread(facts, &spread.argument, pos, arrays);
            } else {
                if let Some(value) = item.as_expression() {
                    self.slots.push(Slot {
                        pos: *pos,
                        value,
                        collection: false,
                    });
                }
                pos.index += 1;
            }
        }
    }
}

impl FragmentBindings {
    pub(super) fn slots<'a>(&self, args: &'a [Argument<'a>], arrays: &Arrays<'a>) -> Vec<Slot<'a>> {
        let mut expansion = Expansion::default();
        let mut pos = Position::default();
        for value in args {
            if let Argument::SpreadElement(spread) = value {
                expansion.spread(self, &spread.argument, &mut pos, arrays);
            } else if let Some(value) = value.as_expression() {
                expansion.slots.push(Slot {
                    pos,
                    value,
                    collection: false,
                });
                pos.index += 1;
            }
        }
        expansion.slots
    }

    pub(super) fn nested<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        arg: &mut ArgumentPath,
        arrays: &Arrays<'a>,
    ) {
        let mut expansion = Expansion::default();
        expansion.spread(self, expr, &mut Position::default(), arrays);
        for slot in expansion.slots {
            let mut inner = arg.clone();
            inner.collection |= slot.collection;
            inner.prefix.push(super::super::setters::Selector::index(
                slot.pos.index,
                slot.pos.open,
            ));
            self.expose(slot.value, &mut inner, arrays);
        }
    }

    pub(super) fn array_write<'a>(
        &mut self,
        member: &'a MemberExpression<'a>,
        args: &'a [Argument<'a>],
        site: Invocation,
        arrays: &Arrays<'a>,
    ) {
        let Some(method) = member.static_property_name().and_then(|s| s.as_str()) else {
            return;
        };
        if !matches!(method, "push" | "unshift" | "splice" | "fill") {
            return;
        }
        let Some(receiver) = Read::of(member.object()) else {
            return;
        };
        if self.slots(args, arrays).iter().any(|slot| {
            let inserts = match method {
                "splice" => slot.pos.open || slot.pos.index >= 2,
                "fill" => slot.pos.index == 0,
                _ => true,
            };
            inserts && (slot.collection || !Source::of(slot.value).plain(self))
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
