//! A private catalog may expose an exported record through one lookup.
//! Track both exports so that a write through either route revokes the row.
use super::{parent, references};
use no_mistakes_postgres_engine::embedded::{ImportKind, ModuleLiterals};
use no_mistakes_ts_facts::syntax_helpers::cooked_property_key_name;
use oxc_ast::{
    ast::{
        BindingPattern, Declaration, Expression, Function, IdentifierReference, ObjectExpression,
        ObjectPropertyKind, Program, Statement,
    },
    AstKind,
};
use oxc_semantic::{Semantic, SymbolId};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, HashSet};

pub(in super::super) fn calls_only(semantic: &Semantic<'_>, symbol: SymbolId) -> bool {
    references(semantic, symbol).all(|node| {
        let (id, AstKind::CallExpression(call)) = parent(semantic, node) else {
            return false;
        };
        let (_, AstKind::VariableDeclarator(decl)) = parent(semantic, id) else {
            return false;
        };
        let BindingPattern::ObjectPattern(pattern) = &decl.id else {
            return false;
        };
        call.callee.span() == semantic.nodes().kind(node).span()
            && pattern.rest.is_none()
            && pattern.properties.iter().all(|prop| {
                !prop.key.is_computed()
                    && matches!(prop.value, BindingPattern::BindingIdentifier(_))
            })
    })
}

pub(in super::super) fn safe_record(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    reads: &HashSet<u32>,
) -> bool {
    !reads.is_empty()
        && references(semantic, symbol)
            .all(|node| reads.contains(&semantic.nodes().kind(node).span().start))
}

pub(in super::super) fn collect(
    program: &Program<'_>,
    semantic: &Semantic<'_>,
    literals: &mut ModuleLiterals,
) -> HashSet<u32> {
    let mut reads = HashSet::new();
    for stmt in &program.body {
        let Statement::ExportDeclaration(export) = stmt else {
            continue;
        };
        let Declaration::FunctionDeclaration(func) = &export.declaration else {
            continue;
        };
        if let Some((name, entries, positions)) = lookup(func, semantic, literals) {
            literals.add_lookup(name, entries);
            reads.extend(positions);
        }
    }
    reads
}

fn lookup(
    func: &Function<'_>,
    semantic: &Semantic<'_>,
    literals: &ModuleLiterals,
) -> Option<(String, BTreeMap<String, String>, Vec<u32>)> {
    let name = func.id.as_ref()?;
    if func.r#async || func.generator || !calls_only(semantic, name.symbol_id.get()?) {
        return None;
    }
    let object = lookup_target(func)?;
    let catalog = private_catalog(semantic, object)?;
    let (entries, positions) = catalog_entries(catalog, literals)?;
    Some((name.name.to_string(), entries, positions))
}

/// The lookup must return exactly the row indexed by its sole parameter.
fn lookup_target<'a>(func: &'a Function<'_>) -> Option<&'a IdentifierReference<'a>> {
    let [param] = func.params.items.as_slice() else {
        return None;
    };
    let [Statement::ReturnStatement(ret)] = func.body.as_ref()?.statements.as_slice() else {
        return None;
    };
    let Expression::ComputedMemberExpression(member) = ret.argument.as_ref()? else {
        return None;
    };
    let (Expression::Identifier(obj), Expression::Identifier(key)) =
        (&member.object, &member.expression)
    else {
        return None;
    };
    if member.optional
        || param.initializer.is_some()
        || param.pattern.get_binding_identifier()?.name != key.name
    {
        return None;
    }
    Some(obj)
}

/// Only the lookup may reference the module's private const catalog.
fn private_catalog<'a>(
    semantic: &Semantic<'a>,
    obj: &IdentifierReference<'_>,
) -> Option<&'a ObjectExpression<'a>> {
    let symbol = semantic
        .scoping()
        .get_root_binding(obj.name.as_str().into())?;
    let mut uses = references(semantic, symbol);
    if semantic.nodes().kind(uses.next()?).span() != obj.span || uses.next().is_some() {
        return None;
    }
    let id = semantic.scoping().symbol_declaration(symbol);
    let AstKind::VariableDeclarator(decl) = semantic.nodes().kind(id) else {
        return None;
    };
    let (decl_id, AstKind::VariableDeclaration(var)) = parent(semantic, id) else {
        return None;
    };
    if !var.kind.is_const() || !matches!(semantic.nodes().parent_kind(decl_id), AstKind::Program(_))
    {
        return None;
    }
    let Expression::TSAsExpression(cast) = decl.init.as_ref()? else {
        return None;
    };
    if !cast.type_annotation.is_const_type_reference() {
        return None;
    }
    let Expression::ObjectExpression(catalog) = &cast.expression else {
        return None;
    };
    Some(catalog)
}

/// Keep each accepted reference position for the subsequent write check.
fn catalog_entries(
    catalog: &ObjectExpression<'_>,
    literals: &ModuleLiterals,
) -> Option<(BTreeMap<String, String>, Vec<u32>)> {
    let mut entries = BTreeMap::new();
    let mut positions = Vec::new();
    for property in &catalog.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = property else {
            return None;
        };
        let Expression::Identifier(value) = &prop.value else {
            return None;
        };
        let key = cooked_property_key_name(&prop.key)?;
        if prop.key.is_computed()
            || key == "__proto__"
            || entries
                .insert(key.into_owned(), value.name.to_string())
                .is_some()
        {
            return None;
        }
        literals.get(&value.name, ImportKind::Record)?;
        positions.push(value.span.start);
    }
    (entries.len() <= 64).then_some((entries, positions))
}
