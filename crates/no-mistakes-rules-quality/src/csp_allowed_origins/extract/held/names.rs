//! The header that a name expression stands for.
use super::super::csp_strings::{eval_static_string, is_header_identifier};
use super::super::header_name::HeaderKind;
use super::super::scopes::LexicalScopes;
use crate::csp_allowed_origins::findings::Sender;
use crate::csp_allowed_origins::finite::{FiniteExpr, MAX_EVAL_DEPTH};
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;

/// Whether the browser enforces what is sent at a place.
#[derive(Clone)]
pub(super) enum Place {
    Enforced,
    Held(Sender),
}

pub(super) struct Names<'s, 'a> {
    pub(super) semantic: &'s Semantic<'a>,
    /// The bindings of the module scope, with its imports.
    pub(super) module: &'s LexicalScopes,
}

impl<'a> Names<'_, 'a> {
    /// `is_header` says that the place can only hold the name of a header, so a
    /// name that cannot be read is unknown and not something else.
    pub(super) fn place(&self, name: &Expression<'a>, is_header: bool) -> Option<Place> {
        let is_header = is_header || trailing_name(name).is_some_and(is_header_identifier);
        match self.eval(name, 0) {
            Some(FiniteExpr::Values(names)) => place_of_names(&names),
            Some(name) => Some(Place::Held(Sender::Named {
                name,
                is_header,
                report_only: false,
                other: false,
            })),
            None => is_header.then_some(Place::Held(Sender::Unknown)),
        }
    }

    fn eval(&self, expr: &Expression<'a>, depth: usize) -> Option<FiniteExpr> {
        if depth >= MAX_EVAL_DEPTH {
            return None;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(identifier) => {
                let scoping = self.semantic.scoping();
                let reference = scoping.get_reference(identifier.reference_id.get()?);
                let symbol = reference.symbol_id()?;
                if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() {
                    return self.module.lookup(identifier.name.as_str()).cloned();
                }
                self.eval(self.const_init(symbol)?, depth + 1)
            }
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(object) = unwrap_ts_wrappers(&member.object) else {
                    return None;
                };
                let reference = self
                    .semantic
                    .scoping()
                    .get_reference(object.reference_id.get()?);
                let Expression::ObjectExpression(object) =
                    unwrap_ts_wrappers(self.const_init(reference.symbol_id()?)?)
                else {
                    return None;
                };
                let value = object
                    .properties
                    .iter()
                    .find_map(|property| match property {
                        ObjectPropertyKind::ObjectProperty(property) => {
                            (static_property_key_name(&property.key)?
                                == member.property.name.as_str())
                            .then_some(&property.value)
                        }
                        _ => None,
                    })?;
                self.eval(value, depth + 1)
            }
            Expression::ConditionalExpression(conditional) => FiniteExpr::choice(
                self.eval(&conditional.consequent, depth + 1)?,
                self.eval(&conditional.alternate, depth + 1)?,
            ),
            other => eval_static_string(other).map(|name| FiniteExpr::literal(name.into_owned())),
        }
    }

    fn const_init(&self, symbol: SymbolId) -> Option<&'a Expression<'a>> {
        let scoping = self.semantic.scoping();
        if !scoping.symbol_flags(symbol).is_const_variable() {
            return None;
        }
        match self.semantic.symbol_declaration(symbol).kind() {
            AstKind::VariableDeclarator(declarator) if declarator.id.is_binding_identifier() => {
                declarator.init.as_ref()
            }
            _ => None,
        }
    }
}

pub(super) fn place_of_names(names: &[String]) -> Option<Place> {
    Some(match HeaderKind::of(names)? {
        HeaderKind::Enforced => Place::Enforced,
        HeaderKind::ReportOnly => Place::Held(Sender::ReportOnly),
    })
}

/// `headers` of `headers` and `response.headers`, or `getHeaders` of `getHeaders()`.
pub(super) fn trailing_name<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        Expression::CallExpression(call) => trailing_name(&call.callee),
        _ => None,
    }
}
