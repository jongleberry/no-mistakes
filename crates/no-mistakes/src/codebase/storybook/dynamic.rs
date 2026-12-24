//! Names that a story takes from `import()`, recorded like a static import.
//!
//! Only names that the syntax shows count. A bare `import("./Badge")`, or a
//! module object that is kept or passed on, names no component.

mod syntax;

use super::UsedRuntimeImport;
use no_mistakes_ts_facts::extract::static_import_specifier;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingPattern, CallExpression, Expression,
    ImportExpression, Program, StaticMemberExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashSet;
use syntax::{awaited_import, callee_text, import_expression, react_lazy_callees, then_import};

struct Taken {
    source: String,
    imported: String,
    /// The binding of a destructured name, which the story must use.
    local: Option<String>,
    offset: usize,
}

#[derive(Default)]
pub(crate) struct DynamicStoryImports {
    taken: Vec<Taken>,
    /// `callee(() => import("./Badge"))`; counts when `callee` is React's `lazy`.
    lazy: Vec<(String, Taken)>,
}

impl DynamicStoryImports {
    /// `const { Badge } = await import("./Badge")`
    pub(crate) fn record_declarator(&mut self, declarator: &VariableDeclarator<'_>) {
        if let Some(import) = declarator.init.as_ref().and_then(awaited_import) {
            self.record_pattern(import, &declarator.id);
        }
    }

    /// `(await import("./Badge")).Badge`
    pub(crate) fn record_member(&mut self, member: &StaticMemberExpression<'_>) {
        if let Some(import) = awaited_import(&member.object) {
            self.taken
                .extend(taken(import, &member.property.name, None));
        }
    }

    /// `import("./Badge").then((m) => m.Badge)` or `lazy(() => import("./Badge"))`
    pub(crate) fn record_call(&mut self, call: &CallExpression<'_>) {
        let Some(Argument::ArrowFunctionExpression(callback)) = call.arguments.first() else {
            return;
        };
        if let Some(import) = then_import(&call.callee) {
            self.record_callback(import, callback);
            return;
        }
        let import = callback.get_expression().and_then(import_expression);
        if let (Some(callee), Some(import)) = (callee_text(&call.callee), import) {
            self.lazy
                .extend(taken(import, "default", None).map(|taken| (callee, taken)));
        }
    }

    fn record_callback(
        &mut self,
        import: &ImportExpression<'_>,
        callback: &ArrowFunctionExpression<'_>,
    ) {
        let Some(parameter) = callback.params.items.first() else {
            return;
        };
        let BindingPattern::BindingIdentifier(module) = &parameter.pattern else {
            self.record_pattern(import, &parameter.pattern);
            return;
        };
        let mut members = Members {
            object: module.name.as_str(),
            names: Vec::new(),
        };
        members.visit_arrow_function_body(&callback.body);
        let names = members.names.iter();
        self.taken
            .extend(names.filter_map(|name| taken(import, name, None)));
    }

    fn record_pattern(&mut self, import: &ImportExpression<'_>, pattern: &BindingPattern<'_>) {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return;
        };
        for property in &object.properties {
            let name = property.key.static_name();
            if let (Some(name), BindingPattern::BindingIdentifier(local)) = (
                name.as_ref().and_then(|name| name.as_str()),
                &property.value,
            ) {
                self.taken
                    .extend(taken(import, name, Some(local.name.to_string())));
            }
        }
    }

    /// `referenced` holds the identifiers that the story uses.
    pub(crate) fn finish(
        self,
        source: &str,
        program: &Program<'_>,
        referenced: &HashSet<&str>,
    ) -> Vec<UsedRuntimeImport> {
        let callees = react_lazy_callees(program);
        let lazy = self
            .lazy
            .into_iter()
            .filter(|(callee, _)| callees.contains(callee))
            .map(|(_, taken)| taken);
        let used = |taken: &Taken| {
            let local = taken.local.as_deref();
            local.is_none_or(|local| referenced.contains(local))
        };
        self.taken
            .into_iter()
            .chain(lazy)
            .filter(used)
            .map(|taken| UsedRuntimeImport {
                line: crate::codebase::ts_source::byte_offset_to_line(source, taken.offset),
                local: taken.local.unwrap_or_else(|| taken.imported.clone()),
                source: taken.source,
                imported: taken.imported,
                namespace: false,
            })
            .collect()
    }
}

fn taken(import: &ImportExpression<'_>, name: &str, local: Option<String>) -> Option<Taken> {
    Some(Taken {
        source: static_import_specifier(&import.source)?,
        imported: name.to_string(),
        local,
        offset: import.span.start as usize,
    })
}

/// The members that a callback reads from its module parameter.
struct Members<'n> {
    object: &'n str,
    names: Vec<String>,
}

impl<'a> Visit<'a> for Members<'_> {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if matches!(&member.object, Expression::Identifier(object) if object.name == self.object) {
            self.names.push(member.property.name.to_string());
        }
        walk::walk_static_member_expression(self, member);
    }
}
