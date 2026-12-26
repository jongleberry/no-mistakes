use super::members::{record, template_text, text, Member};
use super::{returned::Helpers, LiteralSet, Target};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, Program, Statement, TSLiteral, TSType, TSTypeName,
};
use oxc_span::GetSpan;
use std::collections::{btree_map::Entry, BTreeMap};

/// Module-level `const` bindings and non-generic type aliases in one file.
/// `None` marks an imported, mutable, generic or duplicate binding.
#[derive(Default)]
pub(super) struct ModuleBindings<'a> {
    consts: BTreeMap<&'a str, Option<&'a Expression<'a>>>,
    aliases: BTreeMap<&'a str, Option<&'a TSType<'a>>>,
}

impl<'a> ModuleBindings<'a> {
    pub(super) fn in_module(program: &'a Program<'a>) -> Self {
        let mut bindings = Self::default();
        for statement in &program.body {
            let declaration = match statement {
                Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                    for specifier in import.specifiers.iter().flatten() {
                        // Only this name would otherwise look like a known non-string.
                        if specifier.local().name == "undefined" {
                            insert_unique(&mut bindings.consts, "undefined", None);
                        }
                    }
                    continue;
                }
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                other => other.as_declaration(),
            };
            match declaration {
                Some(Declaration::VariableDeclaration(vars)) => {
                    let is_const = vars.kind.is_const();
                    for var in &vars.declarations {
                        if let BindingPattern::BindingIdentifier(id) = &var.id {
                            let init = if is_const { var.init.as_ref() } else { None };
                            insert_unique(&mut bindings.consts, id.name.as_str(), init);
                        }
                    }
                }
                Some(Declaration::TSTypeAliasDeclaration(alias)) => {
                    let ty = if alias.type_parameters.is_none() {
                        Some(&alias.type_annotation)
                    } else {
                        None
                    };
                    insert_unique(&mut bindings.aliases, alias.id.name.as_str(), ty);
                }
                _ => {}
            }
        }
        bindings
    }

    pub(super) fn resolve_string(&self, name: &str, helpers: &Helpers) -> Member {
        if name == "undefined" && !self.consts.contains_key(name) {
            return Member::NotText;
        }
        let mut visiting = std::collections::BTreeSet::new();
        let mut current = name;
        while let Some((key, Some(expr))) = self.consts.get_key_value(current) {
            if !visiting.insert(key) {
                break;
            }
            match helpers.unwrap(expr) {
                Expression::StringLiteral(value) => return text(value.value.as_str()),
                Expression::TemplateLiteral(template) => return template_text(template),
                Expression::Identifier(next) => current = next.name.as_str(),
                _ => break,
            }
        }
        Member::Unknown
    }
}

fn insert_unique<'a, T>(map: &mut BTreeMap<&'a str, Option<T>>, name: &'a str, value: Option<T>) {
    match map.entry(name) {
        Entry::Vacant(entry) => {
            entry.insert(value);
        }
        Entry::Occupied(mut entry) => {
            entry.insert(None);
        }
    }
}

pub(super) fn from_type(
    source: &str,
    target: &Target,
    bindings: &ModuleBindings<'_>,
    ty: &TSType<'_>,
    set: &mut LiteralSet,
) {
    let mut resolved = BTreeMap::new();
    collect_type(source, target, bindings, ty, &mut resolved, set);
}

fn collect_type<'a>(
    source: &str,
    target: &Target,
    bindings: &ModuleBindings<'a>,
    ty: &TSType<'_>,
    resolved: &mut BTreeMap<&'a str, bool>,
    set: &mut LiteralSet,
) {
    let member = match ty {
        TSType::TSUnionType(union) => {
            for member in &union.types {
                collect_type(source, target, bindings, member, resolved, set);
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
                set,
            );
        }
        TSType::TSTypeReference(reference) => {
            if resolve_alias(source, target, bindings, reference, resolved, set) {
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

fn resolve_alias<'a>(
    source: &str,
    target: &Target,
    bindings: &ModuleBindings<'a>,
    reference: &oxc_ast::ast::TSTypeReference<'_>,
    resolved: &mut BTreeMap<&'a str, bool>,
    set: &mut LiteralSet,
) -> bool {
    if reference.type_arguments.is_some() {
        return false;
    }
    let TSTypeName::IdentifierReference(id) = &reference.type_name else {
        return false;
    };
    let name = id.name.as_str();
    if name == target.name() {
        return false;
    }
    let Some((key, Some(referenced))) = bindings.aliases.get_key_value(name) else {
        return false;
    };
    let mut nested = LiteralSet::default();
    if let Some(&complete) = resolved.get(name) {
        return complete;
    }
    // Active references are cycles. Completed values already reached the parent set.
    resolved.insert(key, false);
    collect_type(source, target, bindings, referenced, resolved, &mut nested);

    if nested.unsupported.is_empty() {
        resolved.insert(key, true);
        set.values.extend(nested.values);
        return true;
    }
    false
}
