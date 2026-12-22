use super::FileFacts;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, Program, Statement, VariableDeclaration,
};
use oxc_semantic::{Semantic, SymbolId};
use std::sync::Arc;

pub(super) fn initial_facts<'ast>(
    program: &'ast Program<'ast>,
    semantic: &Semantic<'ast>,
) -> FileFacts {
    FileFacts {
        const_strings: collect_const_strings(program, semantic),
        ..FileFacts::default()
    }
}

fn collect_const_strings<'ast>(
    program: &'ast Program<'ast>,
    semantic: &Semantic<'ast>,
) -> FxHashMap<SymbolId, Arc<str>> {
    let mut const_strings = FxHashMap::default();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(decl) => Some(decl.as_ref()),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => Some(decl.as_ref()),
                _ => None,
            },
            _ => None,
        };
        if let Some(decl) = declaration {
            record_const_declaration(decl, semantic, &mut const_strings);
        }
    }
    const_strings
}

fn record_const_declaration<'ast>(
    decl: &'ast VariableDeclaration<'ast>,
    semantic: &Semantic<'ast>,
    out: &mut FxHashMap<SymbolId, Arc<str>>,
) {
    if !decl.kind.is_const() {
        return;
    }
    let scope = semantic.scoping();
    for item in &decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &item.id else {
            continue;
        };
        let Some(symbol) = id.symbol_id.get() else {
            continue;
        };
        if scope.symbol_is_mutated(symbol) {
            continue;
        }
        let Some(init) = &item.init else {
            continue;
        };
        if let Some(text) = static_string(init.get_inner_expression()) {
            out.insert(symbol, text);
        }
    }
}

fn static_string(expression: &Expression<'_>) -> Option<Arc<str>> {
    match expression {
        Expression::StringLiteral(lit) => lit.value.as_str().map(Arc::from),
        Expression::TemplateLiteral(tpl) if tpl.expressions.is_empty() => tpl
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked.as_ref())
            .and_then(|cooked| cooked.as_str())
            .map(Arc::from),
        _ => None,
    }
}
