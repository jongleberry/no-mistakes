use super::bindings::ModuleBindings;
use super::{line_number, Collector, LiteralSet, Target};
use no_mistakes_rules_quality::finite_set_consistency::Variant;
use oxc_ast::ast::{
    TSInterfaceDeclaration, TSLiteral, TSSignature, TSType, TSTypeAliasDeclaration,
};

mod lookup;
use lookup::{direct, field, resolve};

type Result<T> = std::result::Result<T, &'static str>;
const REQUIRED: &str = "missing or unsupported property";
const VARIANT: &str = "select exactly one branch with variant: {property: kind, value: issue} and a unique required string literal tag";
const ARRAY: &str = "use [] for each array element, for example tickets.[].state";

#[derive(Clone, Copy)]
enum Root<'a> {
    Alias(&'a TSType<'a>),
    Object(&'a [TSSignature<'a>]),
}

pub(super) fn alias(collector: &mut Collector<'_, '_>, alias: &TSTypeAliasDeclaration<'_>) {
    let root = alias.type_parameters.is_none().then(|| {
        match alias.type_annotation.without_parenthesized() {
            TSType::TSTypeLiteral(object) => Root::Object(&object.members),
            ty => Root::Alias(ty),
        }
    });
    collect(collector, alias.id.name.as_str(), alias.span.start, root);
}

pub(super) fn interface(collector: &mut Collector<'_, '_>, interface: &TSInterfaceDeclaration<'_>) {
    let simple = interface.type_parameters.is_none() && interface.extends.is_empty();
    collect(
        collector,
        interface.id.name.as_str(),
        interface.span.start,
        simple.then_some(Root::Object(&interface.body.body)),
    );
}

fn collect(collector: &mut Collector<'_, '_>, name: &str, start: u32, root: Option<Root<'_>>) {
    for &target in &collector.targets {
        let Target::TypeProperty {
            name: wanted,
            property,
            ignore_null,
            variant,
        } = target
        else {
            continue;
        };
        if wanted != name {
            continue;
        }
        let set = collector
            .sets
            .entry(target.clone())
            .or_insert_with(|| LiteralSet {
                line: line_number(collector.source, start),
                ..Default::default()
            });
        if !set.values.is_empty() || !set.unsupported.is_empty() {
            set.values.clear();
            set.unsupported.insert(set.line);
            continue;
        }
        let result = root.ok_or(REQUIRED).and_then(|root| {
            let mut offset = start;
            let selected = select(
                root,
                property,
                variant.as_ref(),
                &collector.bindings,
                &mut offset,
            );
            set.line = line_number(collector.source, offset);
            let ty = selected?;
            literals(ty, *ignore_null, set)?;
            if set.values.is_empty() {
                return Err(REQUIRED);
            }
            Ok(())
        });
        if let Err(reason) = result {
            set.values.clear();
            set.unsupported.insert(set.line);
            set.property_error = Some(reason);
        }
    }
}

fn select<'a>(
    root: Root<'a>,
    path: &str,
    variant: Option<&Variant>,
    bindings: &ModuleBindings<'a>,
    offset: &mut u32,
) -> Result<&'a TSType<'a>> {
    let mut steps = path.split('.');
    let mut ty = match (root, variant) {
        (Root::Object(fields), None) => direct(fields, steps.next().ok_or(REQUIRED)?, offset)?,
        (Root::Object(_), Some(_)) => return Err(VARIANT),
        (Root::Alias(ty), selector) => match selector {
            Some(tag) => branch(ty, tag, bindings)?,
            None => ty,
        },
    };
    for step in steps {
        if step == "[]" {
            let TSType::TSArrayType(array) = resolve(ty, bindings)? else {
                return Err(ARRAY);
            };
            ty = &array.element_type;
        } else {
            (*offset, ty) = field(ty, step, bindings)?.ok_or(REQUIRED)?;
        }
    }
    Ok(ty)
}

fn branch<'a>(
    ty: &'a TSType<'a>,
    tag: &Variant,
    bindings: &ModuleBindings<'a>,
) -> Result<&'a TSType<'a>> {
    let TSType::TSUnionType(union) = resolve(ty, bindings)? else {
        return Err(VARIANT);
    };
    let mut selected = None;
    for item in &union.types {
        let (_, discriminator) = field(item, &tag.property, bindings)
            .map_err(|_| VARIANT)?
            .ok_or(VARIANT)?;
        if string(discriminator).ok_or(VARIANT)? == tag.value && selected.replace(item).is_some() {
            return Err(VARIANT);
        }
    }
    selected.ok_or(VARIANT)
}

fn string<'a>(ty: &'a TSType<'a>) -> Option<&'a str> {
    let TSType::TSLiteralType(literal) = ty.without_parenthesized() else {
        return None;
    };
    let TSLiteral::StringLiteral(value) = &literal.literal else {
        return None;
    };
    value.value.as_str()
}

fn literals(ty: &TSType<'_>, ignore_null: bool, set: &mut LiteralSet) -> Result<()> {
    match ty.without_parenthesized() {
        TSType::TSUnionType(union) => union
            .types
            .iter()
            .try_for_each(|item| literals(item, ignore_null, set)),
        TSType::TSNullKeyword(_) if ignore_null => Ok(()),
        TSType::TSArrayType(_) => Err(ARRAY),
        _ => {
            set.values.insert(string(ty).ok_or(REQUIRED)?.to_owned());
            Ok(())
        }
    }
}
