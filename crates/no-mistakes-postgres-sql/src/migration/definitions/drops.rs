use super::{qualified_name, Event};
use sqlparser::ast::{DropBehavior, ObjectName, ObjectType, ReferentialAction, Statement};

/// `DROP ...` statements and cascading drops of extensions, domains, and operators.
pub(super) fn record(statement: &Statement, out: &mut Vec<Event>) {
    match statement {
        Statement::Drop {
            object_type,
            names,
            cascade,
            ..
        } => record_object(*object_type, names, *cascade, out),
        Statement::DropExtension(drop)
            if drop.cascade_or_restrict == Some(ReferentialAction::Cascade) =>
        {
            out.push(Event::Reset);
        }
        Statement::DropDomain(drop) if drop.drop_behavior == Some(DropBehavior::Cascade) => {
            out.push(Event::Reset);
        }
        Statement::DropOperator(drop) if drop.drop_behavior == Some(DropBehavior::Cascade) => {
            out.push(Event::Reset);
        }
        Statement::DropOperatorClass(drop) if drop.drop_behavior == Some(DropBehavior::Cascade) => {
            out.push(Event::Reset);
        }
        Statement::DropOperatorFamily(drop)
            if drop.drop_behavior == Some(DropBehavior::Cascade) =>
        {
            out.push(Event::Reset);
        }
        _ => {}
    }
}

fn record_object(
    object_type: ObjectType,
    names: &[ObjectName],
    cascade: bool,
    out: &mut Vec<Event>,
) {
    match object_type {
        ObjectType::Index => out.extend(names.iter().map(|name| {
            qualified_name(name).map_or(Event::Reset, |name| Event::DropIndex(name.into()))
        })),
        ObjectType::Table => {
            out.extend(names.iter().map(|name| {
                qualified_name(name).map_or(Event::Reset, |table| Event::DropTable {
                    table,
                    qualified: name.0.len() == 2,
                })
            }));
            if cascade {
                out.push(Event::Reset);
            }
        }
        ObjectType::View | ObjectType::MaterializedView | ObjectType::Type if !cascade => {
            out.push(Event::ResetDefinitions);
        }
        ObjectType::Schema | ObjectType::MaterializedView | ObjectType::Type | ObjectType::View => {
            out.push(Event::Reset);
        }
        // A cascade can drop functions that take the foreign table's row type.
        ObjectType::ForeignTable if cascade => out.push(Event::Reset),
        _ => {}
    }
}
