use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Declaration, ImportOrExportKind, ModuleExportName, Program, Statement};

pub(crate) type Span = (u32, u32);

/// SQL-slot sentinel for a rejected forwarded application whose SQL position is not proof-ready.
pub(crate) const REJECTED_FORWARDED_SQL_SLOT: usize = usize::MAX;

#[derive(Clone, Debug)]
pub(crate) enum ForwardedKind {
    ExecutorParameter {
        executor: usize,
        sql: usize,
        binds: Option<usize>,
        parameters: usize,
    },
    Reflect {
        root: String,
        method: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct ForwardedSummary {
    pub(crate) kind: ForwardedKind,
    pub(crate) inner: Span,
}

#[derive(Clone, Default)]
pub(crate) struct ForwardedFunctions {
    pub(crate) functions: FxHashMap<String, ForwardedSummary>,
    pub(crate) inner_calls: FxHashMap<Span, String>,
    pub(crate) written: FxHashSet<String>,
    pub(crate) external: FxHashSet<String>,
    pub(crate) wrappers: FxHashSet<String>,
}

pub(crate) fn collect(program: &Program<'_>) -> ForwardedFunctions {
    let mut functions = FxHashMap::default();
    let mut duplicated = FxHashSet::default();
    let mut external = FxHashSet::default();
    for statement in &program.body {
        let (function, exported) = match statement {
            Statement::FunctionDeclaration(function) => (Some(function.as_ref()), false),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => (Some(function.as_ref()), true),
                _ => (None, false),
            },
            _ => (None, false),
        };
        let Some(function) = function else { continue };
        let Some(id) = &function.id else { continue };
        let name = id.name.as_str();
        if exported {
            external.insert(name.to_string());
        }
        if functions.contains_key(name) {
            duplicated.insert(name.to_string());
            continue;
        }
        if let Some(summary) = shapes::summarize(function) {
            functions.insert(name.to_string(), summary);
        }
    }
    for name in &duplicated {
        functions.remove(name);
    }
    if reflect_binding::binds_reflect(program) {
        functions.retain(|_, summary| !matches!(summary.kind, ForwardedKind::Reflect { .. }));
    }
    if functions.is_empty() {
        return ForwardedFunctions::default();
    }
    for statement in &program.body {
        let Statement::ExportNamedDeclaration(export) = statement else {
            continue;
        };
        if export.export_kind == ImportOrExportKind::Type {
            continue;
        }
        for specifier in &export.specifiers {
            if specifier.export_kind == ImportOrExportKind::Type {
                continue;
            }
            let name = match &specifier.local {
                ModuleExportName::IdentifierReference(id) => Some(id.name.as_str()),
                ModuleExportName::IdentifierName(id) => Some(id.name.as_str()),
                ModuleExportName::StringLiteral(_) => None,
            };
            if let Some(name) = name.filter(|name| functions.contains_key(*name)) {
                external.insert(name.to_string());
            }
        }
    }
    let written = writes::written(program, functions.keys().map(String::as_str));
    let inner_calls = functions
        .iter()
        .map(|(name, summary)| (summary.inner, name.clone()))
        .collect();
    ForwardedFunctions {
        functions,
        inner_calls,
        written,
        external,
        wrappers: wrappers(program),
    }
}

fn wrappers(program: &Program<'_>) -> FxHashSet<String> {
    let mut wrappers = FxHashSet::default();
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    wrappers.insert(id.name.to_string());
                }
            }
            Statement::VariableDeclaration(declaration) => {
                for item in &declaration.declarations {
                    let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &item.id else {
                        continue;
                    };
                    let init = item
                        .init
                        .as_ref()
                        .map(no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers);
                    if matches!(
                        init,
                        Some(oxc_ast::ast::Expression::ArrowFunctionExpression(_))
                            | Some(oxc_ast::ast::Expression::FunctionExpression(_))
                    ) {
                        wrappers.insert(id.name.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    wrappers
}

mod reflect_binding;
mod shapes;
mod writes;

#[cfg(test)]
#[path = "forwarding/tests.rs"]
mod tests;
