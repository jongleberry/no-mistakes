use oxc_ast::ast::{
    Argument, AssignmentTargetProperty, ChainElement, ComputedMemberExpression, JSXMemberExpression,
    JSXMemberExpressionObject, StaticMemberExpression, VariableDeclarator,
};

/// The last segment of a [`ModuleRead::path`] for a computed member, which may
/// read any name.
pub const ANY_NAME: &str = "*";

/// A name that a file reads from the value of another module.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModuleRead {
    pub source: String,
    /// `["dates", "format"]` for `require("./lib").dates.format`.
    pub path: Vec<String>,
    pub is_require: bool,
}

impl ModuleRead {
    fn member(&self, name: &str) -> Self {
        let mut read = self.clone();
        if read.path.last().is_none_or(|last| last != ANY_NAME) {
            read.path.push(name.to_string());
        }
        read
    }
}

fn members(modules: &[ModuleRead], name: Option<&str>) -> Vec<ModuleRead> {
    modules.iter().map(|module| module.member(name.unwrap_or(ANY_NAME))).collect()
}

/// Reads through `import`, `require()` and `import()` in any scope. Locals are
/// matched by name without their scope, so a shadowed name can add a read. That
/// keeps a duplicate reported and never hides one.
fn module_reads(
    program: &Program<'_>,
    source: &str,
    imports: &[NamedImport],
    shadowed: &ShadowedCjs,
) -> Vec<ModuleRead> {
    if imports.is_empty() && !source.contains("require") && !source.contains("import(") {
        return Vec::new();
    }
    let mut visitor = ModuleReadVisitor {
        require: !shadowed.require || declares_loader(program),
        bindings: HashMap::new(),
        rebound: false,
        reads: HashSet::new(),
    };
    for import in imports {
        let module = ModuleRead {
            source: import.source.clone(),
            path: Vec::new(),
            is_require: import.is_require,
        };
        let value = if import.imported == "*" { module } else { module.member(&import.imported) };
        visitor.bind_name(&import.local, vec![value]);
    }
    visitor.rebound = false;
    visitor.visit_program(program);
    if visitor.rebound {
        // A function can read a binding that is written further down.
        visitor.visit_program(program);
    }
    let mut reads: Vec<_> = visitor.reads.into_iter().collect();
    reads.sort();
    reads
}

/// `const require = createRequire(import.meta.url)`, or an ambient `declare`,
/// which only gives the loader a type.
fn declares_loader(program: &Program<'_>) -> bool {
    program.body.iter().any(|stmt| match stmt {
        Statement::FunctionDeclaration(function) => {
            function.declare && function.id.as_ref().is_some_and(|id| id.name == "require")
        }
        Statement::VariableDeclaration(var) => var.declarations.iter().any(|decl| {
            let init = decl.init.as_ref().map(Expression::get_inner_expression);
            matches!(&decl.id, BindingPattern::BindingIdentifier(id) if id.name == "require")
                && (var.declare
                    || matches!(init, Some(Expression::CallExpression(call))
                        if call.callee.get_identifier_reference().is_some_and(|id| id.name == "createRequire")))
        }),
        _ => false,
    })
}

struct ModuleReadVisitor {
    require: bool,
    /// The module values that each local may hold.
    bindings: HashMap<String, Vec<ModuleRead>>,
    rebound: bool,
    reads: HashSet<ModuleRead>,
}

impl ModuleReadVisitor {
    fn record(&mut self, reads: &[ModuleRead]) {
        self.reads.extend(reads.iter().filter(|read| !read.path.is_empty()).cloned());
    }

    fn bind_name(&mut self, local: &str, modules: Vec<ModuleRead>) {
        let held = self.bindings.entry(local.to_string()).or_default();
        for module in modules {
            if !held.contains(&module) {
                held.push(module);
                self.rebound = true;
            }
        }
    }

    fn bind(&mut self, pattern: &BindingPattern<'_>, modules: Vec<ModuleRead>) {
        if modules.is_empty() {
            return;
        }
        match pattern {
            BindingPattern::BindingIdentifier(id) => self.bind_name(id.name.as_str(), modules),
            BindingPattern::AssignmentPattern(pattern) => self.bind(&pattern.left, modules),
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    let values = members(&modules, property_key_name(&property.key).as_deref());
                    self.record(&values);
                    self.bind(&property.value, values);
                }
                if let Some(rest) = &object.rest {
                    self.bind(&rest.argument, modules);
                }
            }
            BindingPattern::ArrayPattern(_) => {}
        }
    }

    /// The module values that `expr` may be, each with the path read from it.
    fn modules(&self, expr: &Expression<'_>) -> Vec<ModuleRead> {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => {
                self.bindings.get(id.name.as_str()).cloned().unwrap_or_default()
            }
            Expression::StaticMemberExpression(member) => {
                members(&self.modules(&member.object), Some(member.property.name.as_str()))
            }
            Expression::ComputedMemberExpression(member) => members(
                &self.modules(&member.object),
                static_string_expr(&member.expression).as_deref(),
            ),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    members(&self.modules(&member.object), Some(member.property.name.as_str()))
                }
                _ => Vec::new(),
            },
            Expression::AwaitExpression(expr) => imported_module(&expr.argument),
            call => require_call_specifier(call)
                .filter(|_| self.require)
                .map(|source| ModuleRead { source, path: Vec::new(), is_require: true })
                .into_iter()
                .collect(),
        }
    }

    fn jsx_modules(&self, object: &JSXMemberExpressionObject<'_>) -> Vec<ModuleRead> {
        match object {
            JSXMemberExpressionObject::IdentifierReference(id) => {
                self.bindings.get(id.name.as_str()).cloned().unwrap_or_default()
            }
            JSXMemberExpressionObject::MemberExpression(member) => {
                members(&self.jsx_modules(&member.object), Some(member.property.name.as_str()))
            }
            JSXMemberExpressionObject::ThisExpression(_) => Vec::new(),
        }
    }
}

/// The module of `import("./x")`, without what its promise resolves through.
fn imported_module(expr: &Expression<'_>) -> Vec<ModuleRead> {
    let Expression::ImportExpression(import) = expr.get_inner_expression() else {
        return Vec::new();
    };
    static_string_expr(&import.source)
        .map(|source| ModuleRead { source, path: Vec::new(), is_require: false })
        .into_iter()
        .collect()
}

include!("module_reads_visit.rs");
