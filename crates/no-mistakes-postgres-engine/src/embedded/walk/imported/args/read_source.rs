//! A destructuring source resolved once, answering each property read from
//! the one classification — the per-binding rescans the indexing rule bars.

use super::holder_arms::{merge_arms, Destructured};
use super::holders::const_holder;
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// What the source resolves to before any key is read. `Keyed` and `Choice`
/// answer per key. The rest settle every binding the same way.
enum Resolution {
    Unproven,
    Unreadable,
    Plain,
    Keyed {
        props: std::sync::Arc<[(String, SiteArg)]>,
        open: bool,
        /// Each direct property's last position — a repeated property reads
        /// its last definition at runtime.
        keyed: FxHashMap<String, usize>,
        /// The positions carrying a spread, in order: a keyed read merges
        /// only the ones after its own position, and a spread-free literal
        /// costs a keyed lookup nothing at all.
        spreads: Vec<usize>,
    },
    /// A choice of closed one-property objects. Destructuring their one
    /// property keeps the arm choice without inventing combinations of
    /// properties that runtime cannot choose together.
    Choice(std::sync::Arc<[SiteArg]>),
}

/// The one resolution of a destructuring source, built before its bindings
/// are read: the holder clone or literal reclassification happens once per
/// destructuring, not once per binding.
pub(in crate::embedded::walk) struct ReadSource {
    resolution: Resolution,
}

impl ReadSource {
    pub(in crate::embedded::walk) fn resolve(
        visitor: &ScopeVisitor<'_>,
        init: &Expression<'_>,
    ) -> Self {
        let unresolved = |resolution| Self { resolution };
        let arg = match unwrap_ts_wrappers(init) {
            Expression::Identifier(ident) => {
                let Some(holder) = visitor
                    .literal_objects
                    .holder(&visitor.scopes, ident.name.as_str())
                else {
                    return unresolved(Resolution::Unproven);
                };
                let Some(arg) = holder else {
                    return unresolved(Resolution::Unreadable);
                };
                if super::capture_guard::capture_uncertain(
                    visitor,
                    ident.name.as_str(),
                    ident.span.start,
                ) {
                    return unresolved(Resolution::Unreadable);
                }
                arg
            }
            Expression::ObjectExpression(_) => match const_holder(visitor, init) {
                Some(Holder::Arg(arg)) => arg,
                Some(Holder::Unreadable) => return unresolved(Resolution::Unreadable),
                None => return unresolved(Resolution::Plain),
            },
            _ => return unresolved(Resolution::Unproven),
        };
        let (props, open) = match arg {
            SiteArg::Object(props) => (props, false),
            SiteArg::OpenObject(props) => (props, true),
            SiteArg::Choice(options)
                if options.iter().all(|arm| match arm {
                    SiteArg::Object(props) => props.len() == 1 && props[0].0 != SPREAD,
                    _ => false,
                }) =>
            {
                return unresolved(Resolution::Choice(options));
            }
            _ => return unresolved(Resolution::Unproven),
        };
        let mut keyed = FxHashMap::default();
        let mut spreads = Vec::new();
        for (at, (name, _)) in props.iter().enumerate() {
            if name == SPREAD {
                spreads.push(at);
            } else {
                keyed.insert(name.clone(), at);
            }
        }
        unresolved(Resolution::Keyed {
            props,
            open,
            keyed,
            spreads,
        })
    }

    /// What destructuring `key` out of the source proves, exactly as the
    /// per-binding read did: a spread after the property may overwrite it,
    /// so the read is what the two agree on.
    pub(in crate::embedded::walk) fn read(&self, key: &str) -> Destructured {
        let Resolution::Keyed {
            props,
            open,
            keyed,
            spreads,
        } = &self.resolution
        else {
            return match &self.resolution {
                Resolution::Unproven => Destructured::Unproven,
                Resolution::Unreadable => Destructured::Classified(Holder::Unreadable),
                Resolution::Plain => Destructured::Plain,
                Resolution::Choice(options) => self.choice(options, key),
                Resolution::Keyed { .. } => unreachable!(),
            };
        };
        let Some(&at) = keyed.get(key) else {
            return if *open {
                Destructured::Unproven
            } else {
                Destructured::Plain
            };
        };
        let mut value = props[at].1.clone();
        for &position in &spreads[spreads.partition_point(|&position| position <= at)..] {
            value = merge_arms(value, props[position].1.clone());
        }
        if matches!(value, SiteArg::Scalar | SiteArg::Plain) {
            Destructured::Plain
        } else {
            Destructured::Classified(Holder::Arg(value))
        }
    }

    /// The one property of each arm. A key some arm does not write is not a
    /// proven plain value beside another arm's SQL, so the read stays hidden.
    fn choice(&self, options: &std::sync::Arc<[SiteArg]>, key: &str) -> Destructured {
        let mut values = Vec::with_capacity(options.len());
        for arm in options.iter() {
            let SiteArg::Object(props) = arm else {
                return Destructured::Unproven;
            };
            if props[0].0 != key {
                return Destructured::Classified(Holder::Unreadable);
            }
            values.push(props[0].1.clone());
        }
        Destructured::Classified(Holder::Arg(SiteArg::Choice(values.into())))
    }
}
