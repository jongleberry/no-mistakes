use super::{property_key_name, FileControls, FxHashSet, TSSignature, TSType};
use oxc_ast::ast::Declaration;

fn scalar(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSStringKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSLiteralType(_) => true,
        TSType::TSUnionType(u) => u.types.iter().all(scalar),
        _ => false,
    }
}

pub(super) fn fields(members: &[TSSignature<'_>]) -> FxHashSet<String> {
    let mut seen = FxHashSet::default();
    let mut names = FxHashSet::default();
    for member in members {
        let TSSignature::TSPropertySignature(prop) = member else {
            continue;
        };
        let Some(key) = property_key_name(&prop.key) else {
            continue;
        };
        if prop.key.is_computed() || key == "children" {
            continue;
        }
        if !seen.insert(key.to_string()) {
            names.remove(key.as_ref());
        } else if prop
            .type_annotation
            .as_ref()
            .is_some_and(|a| scalar(&a.type_annotation))
        {
            names.insert(key.to_string());
        }
    }
    names
}

pub(in super::super) fn exported(decl: &Declaration<'_>, facts: &mut FileControls) {
    let (name, members) = match decl {
        Declaration::TSInterfaceDeclaration(i) => (&i.id.name, &i.body.body),
        Declaration::TSTypeAliasDeclaration(a) => {
            let TSType::TSTypeLiteral(t) = &a.type_annotation else {
                return;
            };
            (&a.id.name, &t.members)
        }
        _ => return,
    };
    facts
        .label_fields
        .entry(name.to_string())
        .and_modify(|keys| keys.clear())
        .or_insert_with(|| fields(members));
}
