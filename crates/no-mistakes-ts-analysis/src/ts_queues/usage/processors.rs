//! Which processors modules the handler of a `new Worker(queue, handler)` uses.
//! Why: `docs/graph-edges.md`, "Queue workers and processors modules".

use oxc_ast::ast::{
    IdentifierReference, ImportDeclarationSpecifier, NewExpression, Program, Statement,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, Semantic, SemanticBuilder, SymbolId};
use oxc_syntax::scope::ScopeFlags;
use std::cell::OnceCell;
use std::collections::BTreeSet;

/// The namespace imports of processors modules in one file.
pub(super) struct ProcessorModules<'p> {
    program: &'p Program<'p>,
    /// `(local name, import specifier)`, without type-only imports.
    imports: Vec<(&'p str, String)>,
    semantic: OnceCell<Semantic<'p>>,
}

impl<'p> ProcessorModules<'p> {
    pub(super) fn new(program: &'p Program<'p>) -> Self {
        let mut imports = Vec::new();
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            let specifier = no_mistakes_ts_facts::ast::js_literal(&import.source);
            let file = specifier.rsplit('/').next().unwrap_or("");
            if import.import_kind.is_type() || !file.starts_with("processors") {
                continue;
            }
            for bound in import.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) = bound {
                    imports.push((namespace.local.name.as_str(), specifier.to_string()));
                }
            }
        }
        Self {
            program,
            imports,
            semantic: OnceCell::new(),
        }
    }

    /// The specifiers `worker` is linked to, sorted: the ones its handler
    /// names, or all of them when it names none.
    pub(super) fn used_by(&self, worker: &NewExpression) -> Vec<String> {
        if self.imports.is_empty() {
            return Vec::new();
        }
        let mut used = self.named_by_handler(worker);
        if used.is_empty() {
            used = self
                .imports
                .iter()
                .map(|(_, specifier)| specifier)
                .collect();
        }
        used.into_iter().cloned().collect()
    }

    /// Follows the handler argument through the functions and variables of this
    /// file that it names.
    fn named_by_handler(&self, worker: &NewExpression) -> BTreeSet<&String> {
        let mut used = BTreeSet::new();
        let Some(handler) = worker.arguments.get(1) else {
            return used;
        };
        let semantic = self.semantic.get_or_init(|| {
            let builder = SemanticBuilder::new().with_build_nodes(true);
            builder.build(self.program).semantic
        });
        let scoping = semantic.scoping();
        let mut names = Names {
            scoping,
            pending: Vec::new(),
        };
        names.visit_argument(handler);
        let mut seen = BTreeSet::new();
        while let Some(symbol) = names.pending.pop() {
            if !seen.insert(symbol) {
                continue;
            }
            if scoping.symbol_flags(symbol).is_import() {
                let name = scoping.symbol_name(symbol);
                let imported = self.imports.iter().filter(|(local, _)| *local == name);
                used.extend(imported.map(|(_, specifier)| specifier));
            } else if !scoping.symbol_is_mutated(symbol) {
                // A reassigned binding may hold something else by now.
                match semantic.nodes().kind(scoping.symbol_declaration(symbol)) {
                    AstKind::Function(function) => {
                        names.visit_function(function, ScopeFlags::Function);
                    }
                    AstKind::VariableDeclarator(variable) => {
                        if let Some(init) = &variable.init {
                            names.visit_expression(init);
                        }
                    }
                    _ => {}
                }
            }
        }
        used
    }
}

/// Collects the bindings that the visited code reads as values.
struct Names<'s> {
    scoping: &'s Scoping,
    pending: Vec<SymbolId>,
}

impl<'a> Visit<'a> for Names<'_> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        let Some(reference) = identifier.reference_id.get() else {
            return;
        };
        let reference = self.scoping.get_reference(reference);
        // `typeof processors` in a type uses nothing at run time.
        if reference.flags().is_value() {
            self.pending.extend(reference.symbol_id());
        }
    }

    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        // Another worker's handler is not part of this one.
        if !new_expr.callee.is_specific_id("Worker") {
            walk::walk_new_expression(self, new_expr);
        }
    }
}
