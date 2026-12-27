use super::{line_number, Collector, LiteralSet, Target};
use oxc_ast::ast::{
    PropertyKey, TSInterfaceDeclaration, TSLiteral, TSSignature, TSType, TSTypeAliasDeclaration,
};

pub(super) fn alias(collector: &mut Collector<'_, '_>, alias: &TSTypeAliasDeclaration<'_>) {
    let members = match alias.type_annotation.without_parenthesized() {
        TSType::TSTypeLiteral(object) if alias.type_parameters.is_none() => {
            Some(object.members.as_slice())
        }
        _ => None,
    };
    collect(collector, alias.id.name.as_str(), alias.span.start, members);
}

pub(super) fn interface(collector: &mut Collector<'_, '_>, interface: &TSInterfaceDeclaration<'_>) {
    let simple = interface.type_parameters.is_none() && interface.extends.is_empty();
    collect(
        collector,
        interface.id.name.as_str(),
        interface.span.start,
        simple.then_some(interface.body.body.as_slice()),
    );
}

fn collect(
    collector: &mut Collector<'_, '_>,
    name: &str,
    start: u32,
    members: Option<&[TSSignature<'_>]>,
) {
    for &target in &collector.targets {
        let Target::TypeProperty {
            name: wanted,
            property,
        } = target
        else {
            continue;
        };
        if wanted != name {
            continue;
        }
        let line = line_number(collector.source, start);
        let set = collector
            .sets
            .entry(target.clone())
            .or_insert_with(|| LiteralSet {
                line,
                ..Default::default()
            });
        if !set.values.is_empty()
            || members
                .and_then(|fields| read(collector.source, fields, property, set))
                .is_none()
        {
            set.values.clear();
            set.unsupported.insert(set.line);
        }
    }
}

fn read(
    source: &str,
    members: &[TSSignature<'_>],
    property: &str,
    set: &mut LiteralSet,
) -> Option<()> {
    let mut fields = members.iter().filter_map(|member| {
        let TSSignature::TSPropertySignature(field) = member else {
            return None;
        };
        matches!(&field.key, PropertyKey::StaticIdentifier(id) if id.name == property)
            .then_some(field)
    });
    let field = fields.next()?;
    set.line = line_number(source, field.span.start);
    if field.optional || fields.next().is_some() {
        return None;
    }
    literals(&field.type_annotation.as_ref()?.type_annotation, set)
}

fn literals(ty: &TSType<'_>, set: &mut LiteralSet) -> Option<()> {
    match ty.without_parenthesized() {
        TSType::TSUnionType(union) => union.types.iter().try_for_each(|item| literals(item, set)),
        TSType::TSLiteralType(literal) => {
            let TSLiteral::StringLiteral(value) = &literal.literal else {
                return None;
            };
            set.values.insert(value.value.as_str()?.to_owned());
            Some(())
        }
        _ => None,
    }
}
