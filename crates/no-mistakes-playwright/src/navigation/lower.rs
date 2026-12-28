//! Lowers one parsed file to a [`FileNavigation`].

use super::ir::{Expr, ExprId, FileNavigation, FunctionId, Text, VariableId, MODULE, UNKNOWN};
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;

mod assignments;
mod buffers;
mod classes;
mod expressions;
mod functions;
mod modules;
mod objects;
mod statements;

/// Lower an already parsed program. The caller owns the parse.
pub fn collect(program: &Program<'_>, source: &str) -> FileNavigation {
    let mut lowerer = Lowerer::new(source);
    lowerer.visit_program(program);
    lowerer.finish()
}

type ScopeId = u32;

struct Lowerer<'s> {
    source: &'s str,
    newlines: std::cell::OnceCell<Vec<u32>>,
    file: FileNavigation,
    /// Each text by its hash, or by the next free number after it.
    texts: FxHashMap<u64, Text>,
    /// Items of the lists being lowered. An inner list ends before its outer one.
    items: Vec<ExprId>,
    /// The parent of each scope. The module scope is its own parent.
    scopes: Vec<ScopeId>,
    bindings: FxHashMap<(ScopeId, Text), VariableId>,
    variables: VariableId,
    /// Name reads and writes, resolved once every declaration is known.
    reads: Vec<(ExprId, ScopeId, Text)>,
    writes: Vec<(ExprId, ScopeId, Text)>,
    /// Writes to `object.name` that can be CommonJS exports.
    member_writes: Vec<(ExprId, Text, ExprId)>,
    /// Names the current declaration binds, for `export const ...`.
    declared: Vec<Text>,
    context: Context,
}

/// Where the code being lowered runs.
#[derive(Clone, Copy)]
struct Context {
    scope: ScopeId,
    /// The scope a `var` lands in.
    var_scope: ScopeId,
    /// The scope whose declarations `export` can name.
    export_scope: ScopeId,
    function: FunctionId,
    /// The function whose `this` is visible. Arrow functions keep the outer one.
    this: FunctionId,
    class: Option<super::ir::ClassId>,
}

impl<'s> Lowerer<'s> {
    fn new(source: &'s str) -> Self {
        let mut lowerer = Self {
            source,
            newlines: std::cell::OnceCell::new(),
            file: FileNavigation::default(),
            texts: fx_map(),
            items: Vec::new(),
            scopes: vec![0],
            bindings: fx_map(),
            variables: 0,
            reads: Vec::new(),
            writes: Vec::new(),
            member_writes: Vec::new(),
            declared: Vec::new(),
            context: Context {
                scope: 0,
                var_scope: 0,
                export_scope: 0,
                function: MODULE,
                this: MODULE,
                class: None,
            },
        };
        lowerer.file.expressions.push(Expr::Unknown);
        lowerer.file.functions.push((0, None));
        let any = lowerer.text("*");
        debug_assert_eq!(any, Text::ANY_MEMBER);
        lowerer
    }

    fn push(&mut self, expression: Expr) -> ExprId {
        let id = self.file.expressions.len() as ExprId;
        self.file.expressions.push(expression);
        id
    }

    /// Add an expression that runs with the current function.
    fn effect(&mut self, expression: Expr) -> ExprId {
        let id = self.push(expression);
        self.file.effects.push((self.context.function, id));
        id
    }

    fn read(&mut self, name: &str) -> ExprId {
        let id = self.push(Expr::Unknown);
        let name = self.text(name);
        self.reads.push((id, self.context.scope, name));
        id
    }

    fn write(&mut self, name: &str, value: ExprId) {
        let name = self.text(name);
        self.writes.push((value, self.context.scope, name));
    }

    fn declare(&mut self, scope: ScopeId, name: &str, value: Option<ExprId>) {
        let name = self.text(name);
        let next = self.variables;
        let variable = *self.bindings.entry((scope, name)).or_insert(next);
        if variable == next {
            self.variables += 1;
            if scope == 0 || self.context.function == MODULE {
                self.file.module_variables.push(variable);
            }
        }
        if scope == self.context.export_scope {
            self.declared.push(name);
        }
        if let Some(value) = value {
            self.file.definitions.push((variable, value));
        }
    }

    fn in_scope<T>(&mut self, lower: impl FnOnce(&mut Self) -> T) -> T {
        let outer = self.context;
        self.context.scope = self.scopes.len() as ScopeId;
        self.scopes.push(outer.scope);
        let result = lower(self);
        self.context = outer;
        result
    }

    fn resolve(&self, mut scope: ScopeId, name: Text) -> Option<VariableId> {
        loop {
            if let Some(variable) = self.bindings.get(&(scope, name)) {
                return Some(*variable);
            }
            if scope == 0 {
                return None;
            }
            scope = self.scopes[scope as usize];
        }
    }

    fn finish(mut self) -> FileNavigation {
        for (id, scope, name) in std::mem::take(&mut self.reads) {
            let value = match self.resolve(scope, name) {
                Some(variable) => Expr::Variable(variable),
                None if self.file.text(name) == "undefined" => Expr::Undefined,
                None => Expr::Global(name),
            };
            self.file.expressions[id as usize] = value;
        }
        for (value, scope, name) in std::mem::take(&mut self.writes) {
            if let Some(variable) = self.resolve(scope, name) {
                self.file.definitions.push((variable, value));
            }
        }
        self.file.effects.sort_unstable();
        self.file.returns.sort_unstable();
        self.file.lines.sort_unstable();
        self.file.definitions.sort_unstable();
        self.file.variable_types.sort_unstable();
        self.collect_commonjs_exports();
        let mut exports = std::mem::take(&mut self.file.exports);
        exports.sort_by(|(left, _), (right, _)| self.file.text(*left).cmp(self.file.text(*right)));
        self.file.exports = exports;
        debug_assert!(self
            .file
            .exports
            .windows(2)
            .all(|pair| self.file.text(pair[0].0) <= self.file.text(pair[1].0)));
        debug_assert!(matches!(
            self.file.expressions[UNKNOWN as usize],
            Expr::Unknown
        ));
        self.file
    }
}
