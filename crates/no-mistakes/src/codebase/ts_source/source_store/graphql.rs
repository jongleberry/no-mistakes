use super::{once_lock_slot, SourceStore};
use dashmap::DashMap;
use no_mistakes_ts_facts::ast::{js_literal, template_quasi_text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_span::SourceType;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) type Slots = DashMap<PathBuf, Arc<OnceLock<Arc<Imports>>>>;

#[derive(Default, Debug)]
pub(crate) struct Imports {
    pub specifiers: Vec<String>,
    pub gaps: Vec<String>,
}

impl SourceStore {
    pub(crate) fn has_graphql_imports(&self) -> bool {
        self.graphql.get().is_some()
    }

    pub(crate) fn graphql_imports(&self, path: &Path) -> Arc<Imports> {
        let slot = once_lock_slot(self.graphql.get_or_init(DashMap::new), path.to_owned());
        slot.get_or_init(|| {
            self.increment("graphql.parses", 1);
            Arc::new(match self.read_source_path(path) {
                Ok(source) => parse(&source, path),
                Err(error) => Imports {
                    specifiers: Vec::new(),
                    gaps: vec![format!("Unreadable GraphQL source: {error}")],
                },
            })
        })
        .clone()
    }
}

// `#import` is a graphql-tag loader preprocessing directive outside the GraphQL
// grammar, so a GraphQL parser cannot expose it. The loader scans line-oriented
// comments only until the first document line: `/^#\s?import (.+)$/`.
fn parse(source: &str, path: &Path) -> Imports {
    let mut imports = Imports::default();
    for line in source.split(['\r', '\n']) {
        if !line.is_empty() && !line.starts_with('#') {
            break;
        }
        let Some(capture) = import_capture(line) else {
            continue;
        };
        match static_specifier(path, capture) {
            Ok(specifier) => imports.specifiers.push(specifier),
            Err(gap) => imports.gaps.push(gap),
        }
    }
    imports
}

fn import_capture(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('#')?;
    let mut chars = rest.chars();
    let rest = match chars.next() {
        Some(first) if first.is_whitespace() => chars.as_str(),
        _ => rest,
    };
    rest.strip_prefix("import ")
        .filter(|capture| !capture.is_empty())
}

// The loader inserts the capture into `require(<capture>)` verbatim. Parse that
// JavaScript instead of hand-decoding string literals; non-static expressions
// are resource gaps just like computed imports in TypeScript sources.
fn static_specifier(path: &Path, capture: &str) -> Result<String, String> {
    let source = format!("require({capture});");
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, &source, SourceType::cjs());
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        let error = no_mistakes_ts_facts::syntax_error::describe(&source, &parsed.diagnostics);
        return Err(format!("Invalid GraphQL import {capture:?}: {error}"));
    }
    let expression = (|| {
        let [Statement::ExpressionStatement(statement)] = parsed.program.body.as_slice() else {
            return None;
        };
        let Expression::CallExpression(call) = statement.expression.get_inner_expression() else {
            return None;
        };
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        argument.as_expression().map(unwrap_ts_wrappers)
    })();
    let Some(expression) = expression else {
        return Err(format!("Computed GraphQL import: {capture:?}"));
    };
    match expression {
        Expression::StringLiteral(literal) => Ok(js_literal(literal).into_owned()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            Ok(template_quasi_text(&template.quasis[0]).into_owned())
        }
        _ => Err(format!("Computed GraphQL import: {capture:?}")),
    }
}
