use crate::fetch::helper_url_normalize::{
    expand_const_expr, expand_template_parts, finalize_parts,
};
use crate::fetch::types::{SkippedHttpHelperReason, UrlExtraction};
use crate::fetch::url_extract::{extract_url_from_argument, source_text};
use crate::fetch::visitor::FetchVisitor;
use no_mistakes_ts_facts::ast;
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, Program, TemplateLiteral, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Scoping;
use oxc_span::GetSpan;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::symbol::SymbolId;
use rustc_hash::FxHashMap;

#[derive(Clone, Debug)]
pub(crate) enum ConstUrlExpr {
    Literal(String),
    Template(Vec<TemplatePart>),
    Alias(ReferenceId),
}

#[derive(Clone, Debug)]
pub(crate) enum TemplatePart {
    Static(String),
    Ref(ReferenceId),
    Dynamic,
}

pub(crate) fn collect_const_url_bindings(
    program: &Program<'_>,
    scoping: &Scoping,
) -> (
    FxHashMap<SymbolId, ConstUrlExpr>,
    FxHashMap<ReferenceId, SymbolId>,
) {
    let mut collector = ConstUrlCollector {
        scoping,
        in_const: false,
        bindings: FxHashMap::default(),
        references: FxHashMap::default(),
    };
    collector.visit_program(program);
    (collector.bindings, collector.references)
}

pub(crate) fn resolve_helper_url(
    arguments: &[Argument<'_>],
    url_index: usize,
    visitor: &FetchVisitor<'_>,
) -> Result<UrlExtraction, SkippedHttpHelperReason> {
    use SkippedHttpHelperReason::{DynamicUrl, SpreadBeforeUrl, UnsupportedUrl};

    if arguments
        .iter()
        .take(url_index)
        .any(|arg| matches!(arg, Argument::SpreadElement(_)))
    {
        return Err(SpreadBeforeUrl);
    }
    let Some(arg) = arguments.get(url_index) else {
        return Err(UnsupportedUrl);
    };
    if matches!(arg, Argument::StringLiteral(_)) {
        return Ok(extract_url_from_argument(arg, visitor.source));
    }
    let Some(expr) = arg.as_expression() else {
        return Err(UnsupportedUrl);
    };
    let raw_path = source_text(
        arg.span().start as usize,
        arg.span().end as usize,
        visitor.source,
    )
    .unwrap_or_else(|| "dynamic".to_string());
    match unwrap_expression(expr) {
        Expression::StringLiteral(literal) => {
            let path = ast::js_literal(literal).into_owned();
            Ok(UrlExtraction {
                raw_path: path.clone(),
                path,
                is_dynamic: false,
                is_unsupported: false,
            })
        }
        Expression::TemplateLiteral(template) => {
            let mut flat = Vec::new();
            expand_template_parts(&template_parts(template), visitor, 0, &mut flat);
            finalize_parts(flat, raw_path)
        }
        Expression::Identifier(ident) => {
            let Some(ref_id) = ident.reference_id.get() else {
                return Err(DynamicUrl);
            };
            let Some(const_expr) = visitor
                .const_url_references
                .get(&ref_id)
                .and_then(|symbol| visitor.const_url_bindings.get(symbol))
            else {
                return Err(DynamicUrl);
            };
            let mut flat = Vec::new();
            expand_const_expr(const_expr, visitor, 0, &mut flat);
            finalize_parts(flat, raw_path)
        }
        _ => Err(UnsupportedUrl),
    }
}

struct ConstUrlCollector<'a> {
    scoping: &'a Scoping,
    in_const: bool,
    bindings: FxHashMap<SymbolId, ConstUrlExpr>,
    references: FxHashMap<ReferenceId, SymbolId>,
}

impl<'a> Visit<'a> for ConstUrlCollector<'a> {
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let prev = self.in_const;
        self.in_const = declaration.kind == VariableDeclarationKind::Const;
        walk::walk_variable_declaration(self, declaration);
        self.in_const = prev;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if self.in_const {
            if let (BindingPattern::BindingIdentifier(ident), Some(init)) = (&decl.id, &decl.init) {
                if let (Some(symbol), Some(expr)) =
                    (ident.symbol_id.get(), parse_const_url_expr(init))
                {
                    self.bindings.insert(symbol, expr);
                    for ref_id in self.scoping.get_resolved_reference_ids(symbol) {
                        self.references.insert(*ref_id, symbol);
                    }
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }
}

fn unwrap_expression<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expr {
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            Expression::TSNonNullExpression(inner) => expr = &inner.expression,
            Expression::TSTypeAssertion(inner) => expr = &inner.expression,
            _ => return expr,
        }
    }
}

fn parse_const_url_expr(expr: &Expression<'_>) -> Option<ConstUrlExpr> {
    match unwrap_expression(expr) {
        Expression::StringLiteral(literal) => {
            Some(ConstUrlExpr::Literal(ast::js_literal(literal).into_owned()))
        }
        Expression::TemplateLiteral(template) => {
            Some(ConstUrlExpr::Template(template_parts(template)))
        }
        Expression::Identifier(ident) => ident.reference_id.get().map(ConstUrlExpr::Alias),
        _ => None,
    }
}

fn template_parts(template: &TemplateLiteral<'_>) -> Vec<TemplatePart> {
    let mut parts = Vec::new();
    for (index, quasi) in template.quasis.iter().enumerate() {
        let text = ast::template_quasi_text(quasi);
        if !text.is_empty() {
            parts.push(TemplatePart::Static(text.into_owned()));
        }
        if let Some(expr) = template.expressions.get(index) {
            match unwrap_expression(expr) {
                Expression::StringLiteral(literal) => {
                    parts.push(TemplatePart::Static(ast::js_literal(literal).into_owned()));
                }
                Expression::Identifier(ident) => {
                    parts.push(
                        ident
                            .reference_id
                            .get()
                            .map_or(TemplatePart::Dynamic, TemplatePart::Ref),
                    );
                }
                _ => parts.push(TemplatePart::Dynamic),
            }
        }
    }
    parts
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "helper_url_tests.rs"]
mod tests;
