//! A list of strings handed to a same-file function that only joins it, and an
//! object whose keys or values are joined.
mod choice;
use super::super::derived::joined_object;
use super::super::Domains;
use super::{unwrap_ts_wrappers, BindingPattern, Expression, FxHashMap, FxHashSet, Uses};
use oxc_ast::ast::{
    Argument, CallExpression, Declaration, FormalParameters, IdentifierReference, Program,
    Statement, VariableDeclaration,
};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

/// The span of a function, and the names of its parameters.
type Function = (Span, Vec<Option<String>>);

/// Module functions, and the lists their calls pass.
#[derive(Default)]
pub(super) struct Arguments {
    /// `None` for a name that is declared twice.
    functions: FxHashMap<String, Option<Function>>,
    passed: Vec<Passed>,
    choices: FxHashMap<String, Vec<choice::Choice>>,
    objects: Vec<String>,
    keys: FxHashSet<String>,
    key_reads: FxHashSet<u32>,
    /// A binding named `Object` exists, so `Object.keys` could be anything.
    object_bound: bool,
}

struct Passed {
    list: String,
    at: u32,
    function: String,
    call: u32,
    index: usize,
}

impl Arguments {
    pub(super) fn enter(&mut self, node: AstKind<'_>) {
        match node {
            AstKind::Program(program) => self.module_functions(program),
            AstKind::BindingIdentifier(id) => self.object_bound |= id.name == "Object",
            _ => {}
        }
    }

    fn module_functions(&mut self, program: &Program<'_>) {
        for statement in &program.body {
            match statement {
                Statement::FunctionDeclaration(function) => self.declared(function),
                Statement::VariableDeclaration(declaration) => self.constants(declaration),
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::FunctionDeclaration(function) => self.declared(function),
                    Declaration::VariableDeclaration(declaration) => self.constants(declaration),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn declared(&mut self, function: &oxc_ast::ast::Function<'_>) {
        if let Some(id) = &function.id {
            self.function(id.name.as_str(), function.span, &function.params);
        }
    }

    fn constants(&mut self, declaration: &VariableDeclaration<'_>) {
        for item in &declaration.declarations {
            let (true, BindingPattern::BindingIdentifier(id), Some(init)) =
                (declaration.kind.is_const(), &item.id, &item.init)
            else {
                continue;
            };
            let params = match unwrap_ts_wrappers(init) {
                Expression::ArrowFunctionExpression(arrow) => &arrow.params,
                Expression::FunctionExpression(function) => &function.params,
                _ => continue,
            };
            self.function(id.name.as_str(), init.span(), params);
        }
    }

    fn function(&mut self, name: &str, span: Span, params: &FormalParameters<'_>) {
        let names = params
            .items
            .iter()
            .map(|param| param.pattern.get_identifier_name().map(|n| n.to_string()))
            .collect();
        self.functions
            .entry(name.to_owned())
            .and_modify(|known| *known = None)
            .or_insert(Some((span, names)));
    }
}

impl Uses {
    pub(in super::super) fn note_keys(&mut self, name: &str, at: u32) {
        self.arguments.keys.insert(name.to_owned());
        self.arguments.key_reads.insert(at);
    }

    /// The object of an `Object.keys` or `Object.values` that is only joined.
    pub(in super::super) fn note_object(&mut self, object: &IdentifierReference<'_>) {
        self.safe.insert(object.span.start);
        self.arguments.objects.push(object.name.to_string());
    }

    /// `joinColumns(NAMES, alias)`, decided once every reference is known.
    pub(super) fn note_list_arguments(&mut self, call: &CallExpression<'_>) {
        if let Some(object) = joined_object(call) {
            self.note_object(object);
        }
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        for (index, argument) in call.arguments.iter().enumerate() {
            if matches!(argument, Argument::SpreadElement(_)) {
                return;
            }
            let Some(Expression::Identifier(list)) =
                argument.as_expression().map(unwrap_ts_wrappers)
            else {
                continue;
            };
            if self.strings.contains(list.name.as_str()) && !self.shadows.contains(list) {
                self.safe.insert(list.span.start);
                self.arguments.passed.push(Passed {
                    list: list.name.to_string(),
                    at: list.span.start,
                    function: callee.name.to_string(),
                    call: call.span.start,
                    index,
                });
            }
        }
    }

    /// A list the function does more with than join is as open as any other
    /// argument.
    pub(super) fn settle_arguments(&mut self, domains: &Domains) {
        self.arguments.settle_choices(&mut self.unsafe_names);
        let arguments = std::mem::take(&mut self.arguments);
        if arguments.object_bound {
            self.unsafe_names.extend(arguments.objects);
        }
        // A method call itself counts as a possible mutation in the general
        // assignment analysis. Allow only the exact Object.keys reads here.
        let object_escapes = self
            .references
            .get("Object")
            .is_some_and(|reads| reads.iter().any(|at| !arguments.key_reads.contains(at)));
        for passed in &arguments.passed {
            if object_escapes && arguments.keys.contains(&passed.list) {
                self.unsafe_names.insert(passed.list.clone());
                continue;
            }
            let stable = domains
                .reassigned
                .is_module_binding(&passed.function, passed.call)
                && !domains.reassigned.contains(&passed.function, passed.call);
            let only_joined = match arguments.functions.get(&passed.function) {
                Some(Some((span, params))) if stable => params
                    .get(passed.index)
                    .and_then(Option::as_deref)
                    .is_some_and(|param| {
                        ![param, "arguments"].iter().any(|name| {
                            self.references
                                .get(*name)
                                .is_some_and(|at| at.range(span.start..span.end).next().is_some())
                        })
                    }),
                _ => false,
            };
            if !only_joined {
                self.unsafe_names.insert(passed.list.clone());
                self.references
                    .entry(passed.list.clone())
                    .or_default()
                    .insert(passed.at);
            }
        }
    }
}
