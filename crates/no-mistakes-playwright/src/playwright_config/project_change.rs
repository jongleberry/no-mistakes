use super::ast_nav::{export_expression, lookup, Property};
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectExpression, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Compare both endpoints. A head-only span could hide a removed shared
/// setting, a rename, or a project that used to be a prerequisite.
pub fn outside_projects(path: &Path, before: &str, after: &str, covered: &BTreeSet<&str>) -> bool {
    let read = |source: &str| {
        // The request cache keys programs by checkout path. Never reuse
        // its byte offsets for a different revision of the same file.
        if let Some(cache) =
            crate::ast::current_request_parse_cache().filter(|cache| cache.contains_path(path))
        {
            if let Ok(Some(result)) = cache.with_program(path, source.into(), |program, cached| {
                (cached == source).then(|| entries(program, covered))
            }) {
                return result;
            }
        }
        crate::ast::ParsedProgramCache::default()
            .with_program(path, source.into(), |program, _| entries(program, covered))
            .ok()
            .flatten()
    };
    let (Some(old), Some(new)) = (read(before), read(after)) else {
        return false;
    };
    if old.len() != new.len() {
        return false;
    }
    old.iter().zip(&new).any(|(left, right)| {
        left.name == right.name
            && left.independent
            && right.independent
            && before[..left.start] == after[..right.start]
            && before[left.end..] == after[right.end..]
    })
}

struct Entry {
    name: String,
    start: usize,
    end: usize,
    independent: bool,
}

fn entries<'a>(program: &'a Program<'a>, covered: &BTreeSet<&str>) -> Option<Vec<Entry>> {
    let mut value = export_expression(program)?.get_inner_expression();
    if let Expression::CallExpression(call) = value {
        if !call.callee.is_specific_id("defineConfig") || call.arguments.len() != 1 {
            return None;
        }
        value = call
            .arguments
            .first()?
            .as_expression()?
            .get_inner_expression();
    }
    let Expression::ObjectExpression(root) = value else {
        return None;
    };
    let Property::Value(projects, false) = lookup(root, &BTreeMap::new(), "projects") else {
        return None;
    };
    let Expression::ArrayExpression(array) = projects.value.get_inner_expression() else {
        return None;
    };
    let mut objects = BTreeMap::new();
    let mut entries = Vec::new();
    // The interval before a literal element contains only its separator
    // and trivia, including comments explaining a new worker limit.
    let mut start = array.span.start as usize + 1;
    for element in &array.elements {
        let ArrayExpressionElement::ObjectExpression(object) = element else {
            return None;
        };
        let Property::Value(property, false) = lookup(object, &BTreeMap::new(), "name") else {
            return None;
        };
        let name = literal(&property.value)?;
        if objects.insert(name, object.as_ref()).is_some() {
            return None;
        }
        let end = object.span.end as usize;
        entries.push(Entry {
            name: name.to_owned(),
            start,
            end,
            independent: false,
        });
        start = end;
    }
    let mut pending: Vec<_> = covered.iter().copied().collect();
    let mut required = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if required.insert(name) {
            prerequisites(objects.get(name)?, &mut pending)?;
        }
    }
    for entry in &mut entries {
        entry.independent = !required.contains(entry.name.as_str());
    }
    Some(entries)
}

fn literal<'a>(value: &'a Expression<'a>) -> Option<&'a str> {
    match value.get_inner_expression() {
        Expression::StringLiteral(text) => text.value.as_str(),
        _ => None,
    }
}

fn prerequisites<'a>(object: &'a ObjectExpression<'a>, pending: &mut Vec<&'a str>) -> Option<()> {
    let bindings = BTreeMap::new();
    match lookup(object, &bindings, "dependencies") {
        Property::Absent => {}
        Property::Value(property, _) => {
            let Expression::ArrayExpression(array) = property.value.get_inner_expression() else {
                return None;
            };
            for item in &array.elements {
                pending.push(literal(item.as_expression()?)?);
            }
        }
        _ => return None,
    }
    match lookup(object, &bindings, "teardown") {
        Property::Absent => {}
        Property::Value(property, _) => pending.push(literal(&property.value)?),
        _ => return None,
    }
    Some(())
}
