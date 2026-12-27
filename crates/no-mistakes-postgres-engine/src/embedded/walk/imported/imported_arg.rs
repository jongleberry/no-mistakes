//! Whether a call hands over an imported value a fixed helper text cannot bind.

use super::super::ScopeVisitor;
use super::{args::classify, constants::may_be_non_call_fragment};
use crate::embedded::helpers::SiteArg;
use oxc_ast::ast::{Argument, CallExpression};

/// Whether the call hands over an import whose export the projection must
/// settle before the helper's fixed text can be trusted. The fragment scan is
/// the same shape test, with local fragments already covered by the fixed-text
/// fragment check beside this one.
pub(in crate::embedded::walk) fn has_imported_arg(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> bool {
    classify(visitor, call).is_some_and(|(args, _)| args.iter().any(SiteArg::holds_imported))
        || call.arguments.iter().any(|argument| match argument {
            Argument::SpreadElement(spread) => may_be_non_call_fragment(visitor, &spread.argument),
            other => other
                .as_expression()
                .is_some_and(|expression| may_be_non_call_fragment(visitor, expression)),
        })
}
