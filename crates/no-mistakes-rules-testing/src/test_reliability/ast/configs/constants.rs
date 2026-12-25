use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::counts::Held;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;
use std::cell::{Cell, RefCell};

/// How many calls and members of its own one file is read through. A function
/// that calls another one twice doubles the work at each step.
const MAX_STEPS: usize = 1000;

/// How many constants one name is followed through.
const MAX_ALIASES: usize = 20;

/// What reading one file has found out so far.
#[derive(Default)]
pub(in super::super) struct ReadConstants<'ast> {
    /// The configurations of constants that were read before. A constant that
    /// names another one twice would double the work at each step.
    known: RefCell<FxHashMap<(usize, bool), Configs<'ast>>>,
    /// What the parameters of called functions hold: every argument, because
    /// the nested values of a result are read after the call.
    arguments: RefCell<FxHashMap<SymbolId, Configs<'ast>>>,
    /// The same arguments as values, for those that are a retry count.
    held: RefCell<FxHashMap<SymbolId, Vec<Held<'ast>>>>,
    /// The functions whose call is being read, by their position.
    pub(super) active: RefCell<Vec<u32>>,
    steps: Cell<usize>,
}

impl<'ast> ReadConstants<'ast> {
    /// Counts one more step. False when the file takes too many.
    pub(super) fn step(&self) -> bool {
        self.steps.set(self.steps.get() + 1);
        self.steps.get() <= MAX_STEPS
    }

    /// Adds what one call passes for a parameter.
    pub(super) fn bind(&self, parameter: SymbolId, argument: Configs<'ast>, value: Held<'ast>) {
        let mut held = self.held.borrow_mut();
        held.entry(parameter).or_default().push(value);
        let mut arguments = self.arguments.borrow_mut();
        let bound = match arguments.remove(&parameter) {
            Some(earlier) if !earlier.same(&argument) => Configs::either([earlier, argument]),
            _ => argument,
        };
        arguments.insert(parameter, bound);
        // Constants in the function may be made from the parameter.
        self.known.borrow_mut().clear();
    }

    pub(super) fn held(&self, parameter: SymbolId) -> Option<Vec<Held<'ast>>> {
        self.held.borrow().get(&parameter).cloned()
    }
}

impl<'ast> Collector<'_, 'ast> {
    /// Every configuration that `expression` can evaluate to.
    pub(in super::super) fn configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        let resolved = self.resolve_const(expression);
        if let Expression::Identifier(name) = unwrap_ts_wrappers(resolved) {
            let arguments = self.read_constants.arguments.borrow();
            let symbol = self.bindings.symbol(name);
            if let Some(argument) = symbol.and_then(|symbol| arguments.get(&symbol)) {
                return argument.clone();
            }
        }
        if std::ptr::eq(resolved, expression) {
            return self.read_configs(expression, runner);
        }
        let known = &self.read_constants.known;
        let key = (
            std::ptr::from_ref(resolved).addr(),
            runner == Runner::Vitest,
        );
        if let Some(known) = known.borrow().get(&key) {
            return known.clone();
        }
        // Stands for a constant that is made from itself.
        known.borrow_mut().insert(key, Configs::unread(resolved));
        let configs = self.read_configs(resolved, runner);
        known.borrow_mut().insert(key, configs.clone());
        configs
    }

    /// The value of a variable that is set once, or `expression` itself.
    pub(super) fn resolve_const(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> &'ast Expression<'ast> {
        let mut value = expression;
        for _ in 0..MAX_ALIASES {
            let Expression::Identifier(name) = unwrap_ts_wrappers(value) else {
                break;
            };
            let Some(initializer) = self.initializer(name) else {
                break;
            };
            value = initializer;
        }
        value
    }

    pub(super) fn initializer(
        &self,
        name: &IdentifierReference<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let scope = self.bindings.semantic.scoping();
        let nodes = self.bindings.semantic.nodes();
        let symbol = self.bindings.symbol(name)?;
        let declaration = nodes
            .kind(scope.symbol_declaration(symbol))
            .as_variable_declarator()?;
        // A function can use a constant that is declared after it.
        let later = || {
            let mut around = nodes.ancestor_kinds(name.node_id.get());
            around.any(|kind| {
                matches!(
                    kind,
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                ) && !kind.span().contains_inclusive(declaration.span)
            })
        };
        let set_once = !scope.symbol_is_mutated(symbol)
            && scope.symbol_declarations(symbol).count() == 1
            && declaration.id.is_binding_identifier();
        (set_once && (declaration.span.end <= name.span.start || later()))
            .then_some(declaration.init.as_ref())?
    }
}
