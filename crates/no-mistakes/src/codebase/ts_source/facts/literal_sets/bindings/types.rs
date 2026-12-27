use super::super::members::{record, template_text, text, Member};
use super::{LiteralSet, ModuleBindings, Target};
use oxc_ast::ast::{
    Expression, TSIndexedAccessType, TSLiteral, TSType, TSTypeName, TSTypeQueryExprName,
    TSTypeReference,
};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

// Utility operands need independent values even when they reference the same alias.
type Resolved<'a> = BTreeMap<(&'a str, bool), Option<BTreeSet<String>>>;

pub(in super::super) fn from_type(
    source: &str,
    target: &Target,
    bindings: &ModuleBindings<'_>,
    ty: &TSType<'_>,
    set: &mut LiteralSet,
) {
    let mut resolved = BTreeMap::new();
    collect_type(source, target, bindings, ty, &mut resolved, false, set);
}

fn collect_type<'a>(
    source: &str,
    target: &Target,
    bindings: &ModuleBindings<'a>,
    ty: &TSType<'_>,
    resolved: &mut Resolved<'a>,
    operand: bool,
    set: &mut LiteralSet,
) {
    let member = match ty {
        TSType::TSUnionType(union) => {
            for member in &union.types {
                collect_type(source, target, bindings, member, resolved, operand, set);
            }
            return;
        }
        TSType::TSParenthesizedType(group) => {
            return collect_type(
                source,
                target,
                bindings,
                &group.type_annotation,
                resolved,
                operand,
                set,
            );
        }
        TSType::TSTypeReference(reference) => {
            if resolve_reference(source, target, bindings, reference, resolved, operand, set) {
                return;
            }
            Member::Unknown
        }
        TSType::TSIndexedAccessType(indexed) if operand => {
            if let Some(values) = array_literals(bindings, indexed) {
                set.values.extend(values);
                return;
            }
            Member::Unknown
        }
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(value) => text(value.value.as_str()),
            // `ts-literal-union` promises string literals only.
            _ if matches!(target, Target::Alias(_)) => Member::Unknown,
            TSLiteral::TemplateLiteral(template) => template_text(template),
            _ => Member::NotText,
        },
        TSType::TSNullKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSVoidKeyword(_)
        | TSType::TSNeverKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSBigIntKeyword(_)
            if matches!(target, Target::StringUnion(_)) =>
        {
            Member::NotText
        }
        _ => Member::Unknown,
    };
    record(source, ty.span(), member, set);
}

fn resolve_reference<'a>(
    source: &str,
    target: &Target,
    bindings: &ModuleBindings<'a>,
    reference: &TSTypeReference<'_>,
    resolved: &mut Resolved<'a>,
    operand: bool,
    set: &mut LiteralSet,
) -> bool {
    let TSTypeName::IdentifierReference(id) = &reference.type_name else {
        return false;
    };
    let name = id.name.as_str();
    if let Some(args) = &reference.type_arguments {
        let [left, right] = args.params.as_slice() else {
            return false;
        };
        if !bindings.module
            || !matches!(name, "Extract" | "Exclude")
            || bindings.aliases.contains_key(name)
        {
            return false;
        }
        let mut read = |ty| {
            let mut part = LiteralSet::default();
            collect_type(source, target, bindings, ty, resolved, true, &mut part);
            part
        };
        let mut members = read(left);
        let filter = read(right);
        if !members.unsupported.is_empty() || !filter.unsupported.is_empty() {
            return false;
        }
        members
            .values
            .retain(|value| filter.values.contains(value) == (name == "Extract"));
        set.values.extend(members.values);
        return true;
    }
    if name == target.name() {
        return false;
    }
    let Some((&key, Some(referenced))) = bindings.aliases.get_key_value(name) else {
        return false;
    };
    if let Some(cached) = resolved.get(&(key, operand)) {
        let Some(values) = cached else { return false };
        set.values.extend(values.iter().cloned());
        return true;
    }
    // An active or incomplete alias cannot supply a partial operand.
    resolved.insert((key, operand), None);
    let mut nested = LiteralSet::default();
    collect_type(
        source,
        target,
        bindings,
        referenced,
        resolved,
        operand,
        &mut nested,
    );
    if !nested.unsupported.is_empty() {
        return false;
    }
    set.values.extend(nested.values.iter().cloned());
    resolved.insert((key, operand), Some(nested.values));
    true
}

fn array_literals(
    bindings: &ModuleBindings<'_>,
    indexed: &TSIndexedAccessType<'_>,
) -> Option<BTreeSet<String>> {
    if !matches!(indexed.index_type, TSType::TSNumberKeyword(_)) {
        return None;
    }
    let TSType::TSTypeQuery(query) = indexed.object_type.without_parenthesized() else {
        return None;
    };
    let TSTypeQueryExprName::IdentifierReference(id) = &query.expr_name else {
        return None;
    };
    // An explicit annotation can widen the tuple even with an as const initializer.
    if bindings.annotated.contains(id.name.as_str()) {
        return None;
    }
    let mut init = *bindings.consts.get(id.name.as_str())?.as_ref()?;
    // satisfies checks assignability without widening the asserted tuple.
    while let Expression::TSSatisfiesExpression(check) = init.without_parentheses() {
        init = &check.expression;
    }
    let Expression::TSAsExpression(cast) = init.without_parentheses() else {
        return None;
    };
    if !cast.type_annotation.is_const_type_reference() {
        return None;
    }
    let Expression::ArrayExpression(array) = &cast.expression else {
        return None;
    };
    array
        .elements
        .iter()
        .map(|element| {
            let Expression::StringLiteral(value) = element.as_expression()? else {
                return None;
            };
            value.value.as_str().map(str::to_owned)
        })
        .collect()
}
