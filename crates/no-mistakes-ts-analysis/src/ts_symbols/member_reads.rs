use std::collections::BTreeSet;

use oxc_ast::ast::{
    Argument, AssignmentTargetProperty, ChainElement, ComputedMemberExpression, IfStatement, JSXMemberExpression,
    JSXMemberExpressionObject, StaticMemberExpression,
    VariableDeclarator,
};

/// The last segment of a [`MemberRead::path`] for a computed member, which may
/// read any name.
pub const ANY_NAME: &str = "*";

/// A name that a file reads from the value of another module.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemberRead {
    pub source: String,
    /// `["dates", "format"]` for `require("./lib").dates.format`.
    pub path: Vec<String>,
    pub is_require: bool,
    /// The keys of the local object, or of this file's exports, that hold the module.
    pub within: Vec<String>,
}

/// What a file takes from the values of other modules, beside its `imports`. The
/// `ModuleRead` of the module facts has no member paths and counts a module that
/// is passed on as one whose every name is read, which `unique-exports` must not.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MemberReads {
    /// Names that the file reads.
    pub names: Vec<MemberRead>,
    /// Modules that the exports pass on whole, such as `module.exports = { ...posts }`.
    pub passed_on: Vec<MemberRead>,
}

impl MemberRead {
    fn whole(source: String, is_require: bool) -> Self {
        Self { source, path: Vec::new(), is_require, within: Vec::new() }
    }

    pub fn import_kind(&self) -> no_mistakes_ts_facts::extract::ImportKind {
        if self.is_require {
            no_mistakes_ts_facts::extract::ImportKind::Require
        } else {
            no_mistakes_ts_facts::extract::ImportKind::Static
        }
    }

    /// `name` of this value. No name is a computed member, which reads any name
    /// of a module, but only picks one of the modules that an object holds.
    fn member(&self, name: Option<&str>) -> Option<Self> {
        let mut read = self.clone();
        if !read.within.is_empty() {
            let key = read.within.remove(0);
            return (name == Some(key.as_str())).then_some(read);
        }
        if read.path.last().is_none_or(|last| last != ANY_NAME) {
            read.path.push(name.unwrap_or(ANY_NAME).to_string());
        }
        Some(read)
    }

    fn held_by(mut self, key: &str) -> Self {
        self.within.insert(0, key.to_string());
        self
    }
}

fn members(modules: &[MemberRead], name: Option<&str>) -> Vec<MemberRead> {
    modules.iter().filter_map(|module| module.member(name)).collect()
}

/// Values that one local may hold before its next values read any name.
const MAX_HELD: usize = 64;

/// Reads through `import`, `require()` and `import()` in any scope. Locals are
/// matched by name without their scope, so a shadowed name can add a read, which
/// keeps a duplicate reported. In a choice between modules it can also hide a
/// read, because `chosen` keeps only what both sides hold.
fn member_reads(
    program: &Program<'_>,
    source: &str,
    imports: &[NamedImport],
    shadowed: &ShadowedCjs,
) -> MemberReads {
    if imports.is_empty() && !source.contains("require") && !source.contains("import(") {
        return Default::default();
    }
    let mut visitor = MemberReadVisitor {
        require: !shadowed.require || declares_loader(program, imports),
        bindings: HashMap::new(),
        rebound: false,
        reads: BTreeSet::new(),
        shadowed,
        passed_on: BTreeSet::new(),
    };
    for import in imports {
        let mut module = MemberRead::whole(import.source.clone(), import.is_require);
        if import.imported != "*" {
            module.path.push(import.imported.clone());
        }
        visitor.bind_name(&import.local, vec![module]);
    }
    visitor.rebound = false;
    visitor.visit_program(program);
    if visitor.rebound {
        // A function can read a binding that is written further down.
        visitor.passed_on.clear();
        visitor.visit_program(program);
    }
    MemberReads {
        names: visitor.reads.into_iter().collect(),
        passed_on: visitor.passed_on.into_iter().collect(),
    }
}

/// `const require = createRequire(import.meta.url)`, the same through a helper
/// (`makeRequire(import.meta.url)`), a `require` that another module exports, or
/// an ambient `declare`, which only gives the loader a type. A helper that returns
/// something else can only add reads, which keeps a duplicate reported.
fn declares_loader(program: &Program<'_>, imports: &[NamedImport]) -> bool {
    imports.iter().any(|import| import.local == "require")
        || program.body.iter().any(|stmt| match stmt {
        Statement::FunctionDeclaration(function) => {
            function.declare && function.id.as_ref().is_some_and(|id| id.name == "require")
        }
        Statement::VariableDeclaration(var) => var.declarations.iter().any(|decl| {
            let init = decl.init.as_ref().map(Expression::get_inner_expression);
            matches!(&decl.id, BindingPattern::BindingIdentifier(id) if id.name == "require")
                && (var.declare
                    || matches!(init, Some(Expression::CallExpression(_))))
        }),
        _ => false,
    })
}

struct MemberReadVisitor<'s> {
    require: bool,
    /// The module values that each local may hold.
    bindings: HashMap<String, Vec<MemberRead>>,
    rebound: bool,
    reads: BTreeSet<MemberRead>,
    shadowed: &'s ShadowedCjs,
    passed_on: BTreeSet<MemberRead>,
}

impl MemberReadVisitor<'_> {
    fn record(&mut self, reads: &[MemberRead]) {
        self.reads.extend(reads.iter().filter(|read| read.within.is_empty() && !read.path.is_empty()).cloned());
    }

    fn bind_name(&mut self, local: &str, modules: Vec<MemberRead>) {
        let held = self.bindings.entry(local.to_string()).or_default();
        for mut module in modules {
            if held.len() >= MAX_HELD {
                module.within.clear();
                module.path = vec![ANY_NAME.to_string()];
            }
            if !held.contains(&module) {
                held.push(module);
                self.rebound = true;
            }
        }
    }

    fn bind(&mut self, pattern: &BindingPattern<'_>, modules: Vec<MemberRead>) {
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
}

include!("member_reads_visit.rs");
include!("member_reads_values.rs");
