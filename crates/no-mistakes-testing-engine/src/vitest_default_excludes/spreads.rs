use super::arrays::literal_glob;
use super::copies::{safe_array, safe_object};
use super::{extract::VitestImports, Export, SpreadImport};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, Program, Statement,
    VariableDeclarationKind,
};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) enum Spread<T> {
    Literal(T),
    Imported(SpreadImport),
    Var,
    Unknown,
}

pub fn has_candidate_exports(program: &Program<'_>) -> bool {
    export_literals(program).next().is_some()
}

pub(super) fn exports<'a>(
    program: &'a Program<'a>,
    imports: &VitestImports<'_, 'a>,
    source: &str,
) -> FxHashMap<String, Export> {
    export_literals(program)
        .filter_map(|(name, init)| {
            let symbol = name.symbol_id.get()?;
            let value = match unwrap_ts_wrappers(init) {
                Expression::ObjectExpression(object) if safe_object(imports, symbol) => {
                    imports.object_export(object, source)
                }
                Expression::ArrayExpression(_) if safe_array(imports, symbol) => {
                    Export::Array(literal_array(init)?)
                }
                _ => return None,
            };
            Some((name.name.to_string(), value))
        })
        .collect()
}

fn export_literals<'a>(
    program: &'a Program<'a>,
) -> impl Iterator<Item = (&'a oxc_ast::ast::BindingIdentifier<'a>, &'a Expression<'a>)> {
    program
        .body
        .iter()
        .filter_map(|statement| {
            let Statement::ExportDeclaration(export) = statement else {
                return None;
            };
            let Declaration::VariableDeclaration(declaration) = &export.declaration else {
                return None;
            };
            declaration.kind.is_const().then_some(declaration)
        })
        .flat_map(|declaration| &declaration.declarations)
        .filter_map(|declaration| {
            let BindingPattern::BindingIdentifier(name) = &declaration.id else {
                return None;
            };
            let expr = declaration.init.as_ref()?;
            matches!(
                unwrap_ts_wrappers(expr),
                Expression::ArrayExpression(_) | Expression::ObjectExpression(_)
            )
            .then_some((&**name, expr))
        })
}

pub(super) fn relative_imports(program: &Program<'_>) -> FxHashMap<SymbolId, SpreadImport> {
    let mut imports = FxHashMap::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = js_literal(&import.source);
        if import.import_kind.is_type()
            || !(specifier.starts_with("./") || specifier.starts_with("../"))
        {
            continue;
        }
        for binding in import
            .specifiers
            .iter()
            .flatten()
            .filter_map(|binding| match binding {
                ImportDeclarationSpecifier::ImportSpecifier(binding)
                    if !binding.import_kind.is_type() =>
                {
                    Some(binding)
                }
                _ => None,
            })
        {
            if let Some(symbol) = binding.local.symbol_id.get() {
                imports.insert(
                    symbol,
                    SpreadImport {
                        specifier: specifier.to_string(),
                        name: module_export_name(&binding.imported).into_owned(),
                    },
                );
            }
        }
    }
    imports
}

pub(super) fn read<'a, T>(
    expression: &'a Expression<'a>,
    imports: &VitestImports<'_, 'a>,
    literal: impl Fn(&'a Expression<'a>) -> Option<T>,
    safe_references: impl Fn(&VitestImports<'_, 'a>, SymbolId) -> bool,
) -> Spread<T> {
    if let Some(items) = literal(expression) {
        return Spread::Literal(items);
    }
    let Expression::Identifier(identifier) = unwrap_ts_wrappers(expression) else {
        return Spread::Unknown;
    };
    let semantic = imports.semantic;
    let scoping = semantic.scoping();
    let Some(symbol) = identifier
        .reference_id
        .get()
        .and_then(|id| scoping.get_reference(id).symbol_id())
    else {
        return Spread::Unknown;
    };
    if let Some(import) = imports.relative.get(&symbol) {
        return if safe_references(imports, symbol) {
            Spread::Imported(import.clone())
        } else {
            Spread::Unknown
        };
    }
    let declaration = semantic.nodes().kind(scoping.symbol_declaration(symbol));
    if matches!(declaration, AstKind::VariableDeclarator(_))
        && semantic
            .nodes()
            .parent_kind(scoping.symbol_declaration(symbol))
            .as_variable_declaration()
            .is_some_and(|declaration| {
                declaration.kind == VariableDeclarationKind::Var && !declaration.declare
            })
    {
        return Spread::Var;
    }
    if scoping.symbol_flags(symbol).is_const_variable() && safe_references(imports, symbol) {
        if let Some(declaration) = declaration.as_variable_declarator() {
            if declaration.span.end <= identifier.span.start
                && declaration.id.is_binding_identifier()
            {
                if let Some(items) = declaration.init.as_ref().and_then(literal) {
                    return Spread::Literal(items);
                }
            }
        }
    }
    Spread::Unknown
}

pub(super) fn literal_array(expression: &Expression<'_>) -> Option<FxHashSet<String>> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    array
        .elements
        .iter()
        .map(|element| literal_glob(element.as_expression()?).map(|glob| glob.into_owned()))
        .collect()
}
