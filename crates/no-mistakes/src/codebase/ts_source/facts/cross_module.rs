use super::TsFactPlan;
use crate::fx::FxHashSet;
use oxc_ast::ast::{Declaration, Program, Statement, TSType};
use oxc_semantic::{SemanticBuilder, SemanticBuilderReturn};
use std::sync::Arc;

pub mod jsx;
mod returns;

#[derive(Clone, Debug, Default)]
pub struct FileFacts {
    pub never_aliases: Option<FxHashSet<String>>,
    pub returns: crate::fx::FxHashMap<String, jsx::Shape>,
    pub jsx: Option<jsx::FileFacts>,
}

pub fn collect<'a>(
    plan: TsFactPlan,
    source: &str,
    program: &'a Program<'a>,
    semantic: Option<&SemanticBuilderReturn<'a>>,
    symbols: Option<&crate::codebase::ts_symbols::FileSymbols>,
) -> Option<Arc<FileFacts>> {
    if !plan.never_reexports && !plan.component_spreads {
        return None;
    }
    let never_aliases = plan
        .never_reexports
        .then(|| program.body.iter().filter_map(never_alias).collect());
    let needs_jsx = plan.component_spreads && program.source_type.is_jsx();
    let owned = (needs_jsx && semantic.is_none())
        .then(|| SemanticBuilder::new().with_build_nodes(true).build(program));
    let semantic = semantic.or(owned.as_ref());
    let returns = symbols
        .filter(|_| plan.component_spreads)
        .map(|symbols| returns::collect(program, symbols, semantic))
        .unwrap_or_default();
    let jsx = if needs_jsx {
        let semantic = semantic.expect("JSX binding facts need semantic scopes");
        Some(jsx::collect(source, program, &semantic.semantic))
    } else {
        None
    };
    Some(Arc::new(FileFacts {
        never_aliases,
        jsx,
        returns,
    }))
}

fn never_alias<'a>(statement: &'a Statement<'a>) -> Option<String> {
    let alias = match statement {
        Statement::TSTypeAliasDeclaration(alias) => alias,
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::TSTypeAliasDeclaration(alias) => alias,
            _ => return None,
        },
        _ => return None,
    };
    let mut annotation = &alias.type_annotation;
    while let TSType::TSParenthesizedType(inner) = annotation {
        annotation = &inner.type_annotation;
    }
    matches!(annotation, TSType::TSNeverKeyword(_)).then(|| alias.id.name.to_string())
}
