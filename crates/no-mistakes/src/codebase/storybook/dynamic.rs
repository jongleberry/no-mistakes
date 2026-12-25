//! Names that a story takes from `import()`, recorded like a static import.
//!
//! Only names that the syntax shows count. A bare `import("./Badge")`, or a
//! module object that is only passed on, names no component.
//!
//! The `dynamic_import_selectors` facts are not used here. They prove every name
//! of a module or none, and do not prove `<ui.Badge />` on a kept module object.

mod members;
pub(super) mod syntax;

use super::UsedRuntimeImport;
use members::Module;
use no_mistakes_ts_facts::extract::static_import_specifier;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingIdentifier, BindingPattern, CallExpression,
    ImportExpression, Program, StaticMemberExpression, VariableDeclarator,
};
use std::collections::HashSet;
use syntax::{awaited_import, callee_text, react_callees, returned_import, then_import};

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
    /// Module objects that the story keeps; their members are read at the end.
    modules: Vec<Module>,
}

impl DynamicStoryImports {
    /// `const { Badge } = await import("./Badge")`, or `const ui = await …`.
    pub(crate) fn record_declarator(&mut self, declarator: &VariableDeclarator<'_>) {
        let Some(import) = declarator.init.as_ref().and_then(awaited_import) else {
            return;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(module) => self.record_module(import, module),
            pattern => self.record_pattern(import, pattern),
        }
    }

    /// `(await import("./Badge")).Badge`
    pub(crate) fn record_member(&mut self, member: &StaticMemberExpression<'_>) {
        if let Some(import) = awaited_import(&member.object) {
            self.taken
                .extend(taken(import, &member.property.name, None));
        }
    }

    /// `import("./Badge").then((m) => m.Badge)`, or `lazy` with a callback that
    /// returns `import("./Badge")`.
    pub(crate) fn record_call(&mut self, call: &CallExpression<'_>) {
        let Some(Argument::ArrowFunctionExpression(callback)) = call.arguments.first() else {
            return;
        };
        if let Some(import) = then_import(&call.callee) {
            self.record_callback(import, callback);
            return;
        }
        let import = returned_import(callback);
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
        match &parameter.pattern {
            BindingPattern::BindingIdentifier(module) => self.record_module(import, module),
            pattern => self.record_pattern(import, pattern),
        }
    }

    fn record_module(&mut self, import: &ImportExpression<'_>, binding: &BindingIdentifier<'_>) {
        if let Some(source) = static_import_specifier(&import.source) {
            self.modules.push(Module {
                binding: binding.span.start,
                source,
                offset: import.span.start,
            });
        }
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
        let callees = react_callees(program, "lazy");
        let lazy = self
            .lazy
            .into_iter()
            .filter(|(callee, _)| callees.contains(callee))
            .map(|(_, taken)| taken);
        let used = |taken: &Taken| {
            let local = taken.local.as_deref();
            local.is_none_or(|local| referenced.contains(local))
        };
        let members = members::read(&self.modules, program);
        self.taken
            .into_iter()
            .chain(lazy)
            .chain(members)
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
