use super::{Collector, WriteEffect};
use oxc_ast::ast::{BindingPattern, Expression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

/// Keep following a member through literal containers and understood config
/// wrappers. Only the first use can copy the member itself.
#[derive(Default)]
pub(super) struct Container<'ast> {
    member: bool,
    copy: Option<&'ast Expression<'ast>>,
    array_spread: Option<Span>,
}

impl<'ast> Container<'ast> {
    pub(super) fn wrap(
        &mut self,
        reader: &Collector<'_, 'ast>,
        parent: AstKind<'ast>,
        outer: Option<AstKind<'ast>>,
        member: bool,
        symbol: oxc_semantic::SymbolId,
    ) {
        match parent {
            AstKind::SpreadElement(spread) if member => {
                self.copy = reader.literal_member_value(&spread.argument);
                self.member = self.copy.is_some();
            }
            AstKind::ObjectProperty(prop) if member => {
                self.member = reader.literal_member_value(&prop.value).is_some();
            }
            _ => {}
        }
        if matches!(parent, AstKind::SpreadElement(_))
            && matches!(outer, Some(AstKind::ArrayExpression(_)))
            && !self.member
            && !reader.is_unmutated_array_symbol(symbol)
        {
            self.array_spread.get_or_insert(parent.span());
        }
    }

    pub(super) fn spread_effect(&self) -> Option<(u32, bool, WriteEffect<'ast>)> {
        self.array_spread
            .map(|s| (s.end, false, WriteEffect::ArraySpread))
    }

    pub(super) fn is_read(&self, reader: &Collector<'_, 'ast>, parent: AstKind<'ast>) -> bool {
        if !self.member {
            return false;
        }
        match parent {
            AstKind::ExportDefaultDeclaration(_) => true,
            // The alias scan follows subsequent writes and escapes of the binding.
            AstKind::VariableDeclarator(decl)
                if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
            {
                true
            }
            _ => reader.copies_primitives(self.copy),
        }
    }
}

impl Collector<'_, '_> {
    // A shallow copy that escapes can still carry writes through shared objects.
    pub(in super::super) fn copies_primitives(&self, copy: Option<&Expression<'_>>) -> bool {
        match copy {
            Some(Expression::ArrayExpression(array)) => array.elements.iter().all(|element| {
                element.as_expression().is_some_and(|value| self.is_definitely_primitive(value))
            }),
            Some(Expression::ObjectExpression(object)) => object.properties.iter().all(|entry| {
                matches!(entry, ObjectPropertyKind::ObjectProperty(prop) if self.is_definitely_primitive(&prop.value))
            }),
            _ => false,
        }
    }
}
