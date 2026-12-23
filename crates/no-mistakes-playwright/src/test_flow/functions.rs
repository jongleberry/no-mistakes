use super::syntax::Syntax;
use super::{FileFacts, Function};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Declaration,
    ExportDefaultDeclarationKind, Expression, FunctionType, Program, Statement,
    VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::ScopeFlags;

mod params;
use params::params;

const UNSUPPORTED: &str = "the helper has a statement the check cannot follow";

type Lowered = Result<Function, &'static str>;

/// Lowers the top-level functions of a file, so a test that passes a fixture to
/// one of them can be followed.
pub(super) fn collect<'ast>(
    syntax: &Syntax<'_, 'ast>,
    program: &'ast Program<'ast>,
    facts: &mut FileFacts,
) {
    let scope = syntax.semantic.scoping();
    for symbol in scope.symbol_ids() {
        let top_level = scope.symbol_scope_id(symbol) == scope.root_scope_id();
        let name = scope.symbol_name(symbol).into();
        facts.names.insert(symbol, (name, top_level));
    }
    for statement in &program.body {
        match statement {
            Statement::FunctionDeclaration(function) => declared(syntax, function, facts),
            Statement::VariableDeclaration(declaration) => bound(syntax, declaration, facts),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => declared(syntax, function, facts),
                Declaration::VariableDeclaration(declaration) => bound(syntax, declaration, facts),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                let lowered = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        if function.id.is_some() {
                            declared(syntax, function, facts);
                            continue;
                        }
                        lower_function(syntax, function)
                    }
                    declaration => declaration
                        .as_expression()
                        .and_then(|expression| lower_expression(syntax, expression)),
                };
                if let Some(lowered) = lowered {
                    // An anonymous default export is bound as `default`.
                    facts.functions.insert("default".into(), lowered);
                }
            }
            _ => {}
        }
    }
}

fn declared<'ast>(
    syntax: &Syntax<'_, 'ast>,
    function: &oxc_ast::ast::Function<'ast>,
    facts: &mut FileFacts,
) {
    let Some(id) = &function.id else { return };
    let mutated = id
        .symbol_id
        .get()
        .is_some_and(|symbol| syntax.semantic.scoping().symbol_is_mutated(symbol));
    if let Some(lowered) = lower_function(syntax, function).filter(|_| !mutated) {
        facts.functions.insert(id.name.as_str().into(), lowered);
    }
}

fn bound<'ast>(
    syntax: &Syntax<'_, 'ast>,
    declaration: &VariableDeclaration<'ast>,
    facts: &mut FileFacts,
) {
    if !declaration.kind.is_const() {
        return;
    }
    for item in &declaration.declarations {
        let BindingPattern::BindingIdentifier(id) = &item.id else {
            continue;
        };
        if let Some(lowered) = item
            .init
            .as_ref()
            .and_then(|init| lower_expression(syntax, init))
        {
            facts.functions.insert(id.name.as_str().into(), lowered);
        }
    }
}

fn lower_expression<'ast>(
    syntax: &Syntax<'_, 'ast>,
    expression: &Expression<'ast>,
) -> Option<Lowered> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => Some(lower_arrow(syntax, arrow)),
        Expression::FunctionExpression(function) => lower_function(syntax, function),
        _ => None,
    }
}

fn lower_arrow<'ast>(syntax: &Syntax<'_, 'ast>, arrow: &ArrowFunctionExpression<'ast>) -> Lowered {
    let params = params(syntax, &arrow.params)?;
    let body = match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => {
            reject_declarations(&body.statements)?;
            syntax.statements(&body.statements)
        }
        body => body
            .as_expression()
            .and_then(|expression| syntax.concise_body(expression)),
    };
    Ok(Function {
        params,
        body: body.ok_or(UNSUPPORTED)?,
    })
}

/// `None` for a signature without a body, such as a TypeScript overload.
fn lower_function<'ast>(
    syntax: &Syntax<'_, 'ast>,
    function: &oxc_ast::ast::Function<'ast>,
) -> Option<Lowered> {
    let body = function.body.as_ref()?;
    Some((|| {
        if function.generator {
            return Err("the helper is a generator");
        }
        let params = params(syntax, &function.params)?;
        reject_declarations(&body.statements)?;
        Ok(Function {
            params,
            body: syntax.statements(&body.statements).ok_or(UNSUPPORTED)?,
        })
    })())
}

// Lowering stops at a `return`, but a hoisted declaration after it can still be
// called by an earlier statement.
fn reject_declarations(statements: &[Statement<'_>]) -> Result<(), &'static str> {
    #[derive(Default)]
    struct Declarations(bool);
    impl<'ast> Visit<'ast> for Declarations {
        fn visit_function(&mut self, function: &oxc_ast::ast::Function<'ast>, flags: ScopeFlags) {
            self.0 |= function.r#type == FunctionType::FunctionDeclaration;
            walk::walk_function(self, function, flags);
        }
    }
    let mut declarations = Declarations::default();
    for statement in statements {
        declarations.visit_statement(statement);
    }
    (!declarations.0).then_some(()).ok_or(UNSUPPORTED)
}
