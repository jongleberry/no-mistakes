use super::bindings::ModuleBindings;
use super::{line_number, Collector, LiteralSet, Target};
use no_mistakes_rule_kernel::finite_set::ImportedField;
use no_mistakes_rule_kernel::finite_set::Variant;
use oxc_ast::ast::{TSInterfaceDeclaration, TSSignature, TSType, TSTypeAliasDeclaration};

mod literals;
mod lookup;
use literals::{literals, string};
use lookup::{direct, element, field, present, resolve};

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
            ignore_undefined,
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
            invalidate(set);
            continue;
        }
        let result = root.ok_or(REQUIRED).and_then(|root| {
            let mut offsets = Offsets {
                field: start,
                exclusion: start,
            };
            let selected = select(
                root,
                property,
                variant.as_ref(),
                *ignore_undefined,
                &collector.bindings,
                &mut offsets,
                &mut set.exclusions,
            );
            set.line = line_number(collector.source, offsets.field);
            if !set.exclusions.is_empty() {
                set.exclusion_line = line_number(collector.source, offsets.exclusion);
            }
            let ty = selected?;
            literals(ty, *ignore_null, *ignore_undefined, set)?;
            if set.values.is_empty() {
                return Err(REQUIRED);
            }
            Ok(())
        });
        if let Err(reason) = result {
            invalidate(set);
            set.property_error = Some(reason);
        }
    }
}

fn invalidate(set: &mut LiteralSet) {
    set.values.clear();
    if !set.exclusions.is_empty() {
        set.line = set.exclusion_line;
        set.exclusions.clear();
    }
    set.unsupported.insert(set.line);
}

struct Offsets {
    field: u32,
    exclusion: u32,
}

fn select<'a>(
    root: Root<'a>,
    path: &str,
    variant: Option<&Variant>,
    ignore_undefined: bool,
    bindings: &ModuleBindings<'a>,
    offsets: &mut Offsets,
    exclusions: &mut Vec<ImportedField>,
) -> Result<&'a TSType<'a>> {
    let mut steps = path.split('.');
    let mut ty = match (root, variant) {
        (Root::Object(fields), None) => direct(
            fields,
            steps.next().ok_or(REQUIRED)?,
            ignore_undefined,
            &mut offsets.field,
        )?,
        (Root::Object(_), Some(_)) => return Err(VARIANT),
        (Root::Alias(ty), selector) => match selector {
            Some(tag) => branch(ty, tag, bindings, exclusions)?,
            None => ty,
        },
    };
    for step in steps {
        if ignore_undefined {
            ty = present(ty)?;
        }
        if step == "[]" {
            ty = element(ty, bindings)?;
        } else {
            // Report any later failure at the first lookup that deferred an import proof.
            if exclusions.is_empty() {
                offsets.exclusion = offsets.field;
            }
            ty = field(
                ty,
                step,
                bindings,
                ignore_undefined,
                &mut offsets.field,
                exclusions,
            )?;
        }
    }
    Ok(ty)
}

fn branch<'a>(
    ty: &'a TSType<'a>,
    tag: &Variant,
    bindings: &ModuleBindings<'a>,
    exclusions: &mut Vec<ImportedField>,
) -> Result<&'a TSType<'a>> {
    let TSType::TSUnionType(union) = resolve(ty, bindings)? else {
        return Err(VARIANT);
    };
    let mut selected = None;
    for item in &union.types {
        let discriminator =
            field(item, &tag.property, bindings, false, &mut 0, exclusions).map_err(|_| VARIANT)?;
        if string(discriminator).ok_or(VARIANT)? == tag.value && selected.replace(item).is_some() {
            return Err(VARIANT);
        }
    }
    selected.ok_or(VARIANT)
}
