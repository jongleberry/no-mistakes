//! Module-level string constants and named value imports available to derived
//! const-array evaluation.
use super::super::unwrap_ts_wrappers;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::derived_arrays::Val;
use oxc_ast::ast::{
    BindingPattern, Expression, ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement,
    TemplateLiteral, VariableDeclarator,
};

const MAX_CONST_STRING_BYTES: usize = 4096;

#[derive(Clone, Copy)]
pub(in super::super) struct Consts<'a> {
    pub(in super::super) strings: &'a FxHashMap<String, String>,
    pub(in super::super) objects: &'a FxHashMap<String, Val>,
    pub(in super::super) imports: &'a FxHashSet<String>,
    pub(in super::super) object_shadowed: bool,
}

pub(in super::super) fn collect_import_names(program: &Program<'_>) -> FxHashSet<String> {
    let mut names = FxHashSet::default();
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                if named.import_kind != ImportOrExportKind::Type {
                    names.insert(named.local.name.to_string());
                }
            }
        }
    }
    names
}

pub(in super::super) fn maybe_record_const_string(
    item: &VariableDeclarator<'_>,
    const_strings: &mut FxHashMap<String, String>,
) {
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return;
    };
    let Some(init) = item.init.as_ref() else {
        return;
    };
    if let Some(text) = eval_const_string(init, const_strings) {
        const_strings.insert(id.name.to_string(), text);
    }
}

pub(in super::super) fn eval_const_string(
    expr: &Expression<'_>,
    const_strings: &FxHashMap<String, String>,
) -> Option<String> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => {
            let text = s.value.as_str()?;
            (text.len() <= MAX_CONST_STRING_BYTES).then(|| text.to_owned())
        }
        Expression::TemplateLiteral(t) => eval_const_template(t, const_strings),
        Expression::Identifier(id) => const_strings.get(id.name.as_str()).cloned(),
        _ => None,
    }
}

fn eval_const_template(
    t: &TemplateLiteral<'_>,
    const_strings: &FxHashMap<String, String>,
) -> Option<String> {
    let mut out = String::new();
    for (index, quasi) in t.quasis.iter().enumerate() {
        out.push_str(quasi.value.cooked?.as_str()?);
        if let Some(expr) = t.expressions.get(index) {
            out.push_str(&eval_const_string(expr, const_strings)?);
        }
        if out.len() > MAX_CONST_STRING_BYTES {
            return None;
        }
    }
    Some(out)
}

pub(super) fn note_call_reads(
    init: &Expression<'_>,
    name: &str,
    ctx: super::super::derived::Ctx<'_>,
    speculative: &super::super::derived::Vals,
    safe: &mut FxHashSet<u32>,
    spreads: &mut Vec<(String, String)>,
) {
    let risky = ctx.had_opaque() && super::super::derived::chain_has_effects(init);
    let reaches_receiver = super::super::derived::chain_reaches_receiver(init);
    for (span, root) in ctx.receiver_reads() {
        if !risky || (super::super::derived::only_strings(speculative, &root) && !reaches_receiver)
        {
            safe.insert(span);
        }
        spreads.push((name.to_owned(), root));
    }
}

pub(super) fn scan_array_elements<'a>(
    array: &'a oxc_ast::ast::ArrayExpression<'a>,
    name: &str,
    strings: &FxHashSet<String>,
    safe: &mut FxHashSet<u32>,
    spreads: &mut Vec<(String, String)>,
) -> (bool, super::super::derived::Chains) {
    let mut primitive = true;
    let mut chains = super::super::derived::Chains::default();
    for (index, element) in array.elements.iter().enumerate() {
        if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = element {
            if let Expression::Identifier(source) = unwrap_ts_wrappers(&spread.argument) {
                safe.insert(source.span.start);
                if !strings.contains(source.name.as_str()) {
                    primitive = false;
                    spreads.push((name.to_owned(), source.name.to_string()));
                }
            } else {
                primitive = false;
                super::super::derived::note_spread(&spread.argument, index, safe, &mut chains);
            }
        } else {
            primitive &= matches!(
                element.as_expression().map(unwrap_ts_wrappers),
                Some(Expression::StringLiteral(_))
            );
        }
    }
    (primitive, chains)
}

/// The variable declaration a top-level statement holds, exported or not.
pub(in super::super) fn declaration<'s, 'a>(
    statement: &'s super::Statement<'a>,
) -> Option<&'s oxc_ast::ast::VariableDeclaration<'a>> {
    match statement {
        super::Statement::VariableDeclaration(v) => Some(v),
        super::Statement::ExportDeclaration(e) => match &e.declaration {
            super::Declaration::VariableDeclaration(v) => Some(v),
            _ => None,
        },
        _ => None,
    }
}
