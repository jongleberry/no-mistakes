mod fragment;

use super::provenance::RecoveredSql;
use super::{shadows_param, Resolvable};
use crate::embedded::tags::SqlTagNames;
use crate::fx::FxHashMap;
use fragment::{apply_append_statement, resolve_fragment};
use oxc_ast::ast::{
    BindingPattern, Statement, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};

struct BodySource<'a, 's> {
    resolvable: &'s Resolvable<'a>,
    source: &'s str,
    imported_sql_tags: &'s SqlTagNames,
}

#[derive(Clone, Copy)]
pub(super) struct LocalBinding {
    pub(super) index: usize,
    pub(super) immutable: bool,
}

/// Local names point to SQL values so aliases observe later in-place appends.
#[derive(Default)]
struct LocalSql<'a> {
    names: FxHashMap<String, LocalBinding>,
    values: Vec<RecoveredSql>,
    opaque: FxHashMap<String, &'a oxc_ast::ast::Expression<'a>>,
}

impl LocalSql<'_> {
    fn get(&self, name: &str) -> Option<&RecoveredSql> {
        self.values.get(self.names.get(name)?.index)
    }

    fn append(&mut self, name: &str, fragment: RecoveredSql) -> Option<()> {
        self.values
            .get_mut(self.names.get(name)?.index)?
            .append(fragment);
        Some(())
    }
}

/// Straight-line same-file helper bodies: `const`/`let` SQL inits, `.append`
/// mutations, and a final `return`. Control flow, assignment, and parameter
/// identifiers fail closed rather than guessing SQL.
pub(super) fn resolve(
    resolvable: &Resolvable<'_>,
    source: &str,
    depth: u8,
    lookup: &mut impl FnMut(&oxc_ast::ast::CallExpression<'_>, &str, u8) -> Option<RecoveredSql>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    imported_sql_tags: &SqlTagNames,
) -> Option<super::Returned> {
    let context = BodySource {
        resolvable,
        source,
        imported_sql_tags,
    };
    let mut locals = LocalSql::default();
    let mut statements = resolvable.body.statements.iter().peekable();
    while let Some(statement) = statements.next() {
        match statement {
            Statement::EmptyStatement(_) => {}
            Statement::VariableDeclaration(declaration) => {
                bind_declaration(
                    declaration,
                    &context,
                    depth,
                    lookup,
                    is_shadowed,
                    &mut locals,
                )?;
            }
            Statement::ExpressionStatement(statement) => {
                apply_append_statement(
                    statement,
                    &context,
                    depth,
                    lookup,
                    is_shadowed,
                    &mut locals,
                )?;
            }
            Statement::ReturnStatement(ret) => {
                if statements.peek().is_some() {
                    return None;
                }
                let value = ret.argument.as_ref()?;
                if let oxc_ast::ast::Expression::ObjectExpression(object) =
                    value.get_inner_expression()
                {
                    // Closures may capture builders declared after the closure.
                    if locals
                        .opaque
                        .values()
                        .any(|init| super::records::references_builder(init, &locals.names))
                    {
                        return None;
                    }
                    return super::records::collect(object, &locals.names, &locals.values, |tag| {
                        resolve_fragment(tag, &context, depth, lookup, is_shadowed, &locals)
                    });
                }
                if !locals.opaque.is_empty() {
                    return None;
                }
                return resolve_fragment(value, &context, depth, lookup, is_shadowed, &locals)
                    .map(super::Returned::Sql);
            }
            _ => return None,
        }
    }
    None
}

fn bind_declaration<'a>(
    declaration: &'a VariableDeclaration<'a>,
    context: &BodySource<'_, '_>,
    depth: u8,
    lookup: &mut impl FnMut(&oxc_ast::ast::CallExpression<'_>, &str, u8) -> Option<RecoveredSql>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    locals: &mut LocalSql<'a>,
) -> Option<()> {
    if !matches!(
        declaration.kind,
        VariableDeclarationKind::Const | VariableDeclarationKind::Let
    ) {
        return None;
    }
    for declarator in &declaration.declarations {
        bind_declarator(
            declarator,
            declaration.kind,
            context,
            depth,
            lookup,
            is_shadowed,
            locals,
        )?;
    }
    Some(())
}

fn bind_declarator<'a>(
    declarator: &'a VariableDeclarator<'a>,
    kind: VariableDeclarationKind,
    context: &BodySource<'_, '_>,
    depth: u8,
    lookup: &mut impl FnMut(&oxc_ast::ast::CallExpression<'_>, &str, u8) -> Option<RecoveredSql>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    locals: &mut LocalSql<'a>,
) -> Option<()> {
    let BindingPattern::BindingIdentifier(ident) = &declarator.id else {
        return None;
    };
    let name = ident.name.as_str();
    if shadows_param(context.resolvable, name)
        || locals.names.contains_key(name)
        || locals.opaque.contains_key(name)
    {
        return None;
    }
    let init = declarator.init.as_ref()?;
    if let oxc_ast::ast::Expression::Identifier(alias) =
        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(init)
    {
        if let Some(mut binding) = locals.names.get(alias.name.as_str()).copied() {
            binding.immutable &= kind == VariableDeclarationKind::Const;
            locals.names.insert(name.to_string(), binding);
            return Some(());
        }
    }
    let Some(text) = resolve_fragment(init, context, depth, lookup, is_shadowed, locals) else {
        if context.imported_sql_tags.contains(name) {
            return None;
        }
        locals.opaque.insert(name.to_string(), init);
        return Some(());
    };
    let index = locals.values.len();
    locals.values.push(text);
    let immutable = kind == VariableDeclarationKind::Const
        && matches!(
            init.get_inner_expression(),
            oxc_ast::ast::Expression::StringLiteral(_)
        );
    locals
        .names
        .insert(name.to_string(), LocalBinding { index, immutable });
    Some(())
}
