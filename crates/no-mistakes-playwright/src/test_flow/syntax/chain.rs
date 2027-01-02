use super::Syntax;
use crate::test_flow::{ChainHop, LowerError, Value};
use oxc_ast::ast::{
    ChainElement, ChainExpression, ComputedMemberExpression, Expression, StaticMemberExpression,
};

enum RawHop<'a> {
    Static {
        object: &'a Expression<'a>,
        name: &'a str,
        optional: bool,
    },
    Computed {
        object: &'a Expression<'a>,
        key: &'a Expression<'a>,
        optional: bool,
    },
}

impl<'a> RawHop<'a> {
    fn static_hop(member: &'a StaticMemberExpression<'a>) -> Self {
        Self::Static {
            object: &member.object,
            name: member.property.name.as_str(),
            optional: member.optional,
        }
    }

    fn computed_hop(member: &'a ComputedMemberExpression<'a>) -> Self {
        Self::Computed {
            object: &member.object,
            key: &member.expression,
            optional: member.optional,
        }
    }

    fn optional(&self) -> bool {
        match self {
            Self::Static { optional, .. } | Self::Computed { optional, .. } => *optional,
        }
    }

    fn object(&self) -> &'a Expression<'a> {
        match self {
            Self::Static { object, .. } | Self::Computed { object, .. } => object,
        }
    }
}

impl Syntax<'_, '_> {
    pub(super) fn lower_chain(&self, chain: &ChainExpression<'_>) -> Result<Value, LowerError> {
        if let Some(status) = self.navigation_status(chain) {
            return Ok(status);
        }
        self.lower_chain_hops(&chain.expression).ok_or_else(|| {
            self.err(
                chain.span.start,
                "could not lower an optional chaining expression",
            )
        })
    }

    fn lower_chain_hops(&self, element: &ChainElement<'_>) -> Option<Value> {
        let mut raw_hops = Vec::new();
        let mut cur = match element {
            ChainElement::StaticMemberExpression(m) => {
                raw_hops.push(RawHop::static_hop(m));
                &m.object
            }
            ChainElement::ComputedMemberExpression(m) => {
                raw_hops.push(RawHop::computed_hop(m));
                &m.object
            }
            ChainElement::TSNonNullExpression(e) => &e.expression,
            _ => return None,
        };
        loop {
            match cur {
                Expression::TSNonNullExpression(e) => cur = &e.expression,
                Expression::StaticMemberExpression(m) => {
                    raw_hops.push(RawHop::static_hop(m));
                    cur = &m.object;
                }
                Expression::ComputedMemberExpression(m) => {
                    raw_hops.push(RawHop::computed_hop(m));
                    cur = &m.object;
                }
                _ => break,
            }
        }
        raw_hops.reverse();
        let first_opt = raw_hops.iter().position(RawHop::optional)?;
        let base = self.value(raw_hops[first_opt].object()).ok()?;
        let hops = raw_hops[first_opt..]
            .iter()
            .map(|hop| match hop {
                RawHop::Static { name, optional, .. } => Some(ChainHop::Static {
                    name: (*name).to_string(),
                    optional: *optional,
                }),
                RawHop::Computed { key, optional, .. } => Some(ChainHop::Computed {
                    key: self.value(key).ok()?,
                    optional: *optional,
                }),
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Value::OptionalChain(Box::new(base), hops))
    }
}
