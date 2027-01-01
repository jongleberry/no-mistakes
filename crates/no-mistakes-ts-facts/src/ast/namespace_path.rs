//! Member requests travel with the export name through existing export graphs.
//! A dot can be part of a literal property, so keep segments separate from it.
use oxc_ast::ast::Expression;

pub const SEPARATOR: char = '\0';
pub const COMPUTED: &str = "\x01";

pub fn receiver<'a>(value: &'a Expression<'_>) -> Option<(&'a str, u32, String)> {
    let mut object = value.get_inner_expression();
    let mut members = Vec::new();
    while let Some(member) = object.as_member_expression() {
        let property = super::member_property_name(member);
        members.push(
            property
                .filter(|name| !name.contains(SEPARATOR))
                .unwrap_or(COMPUTED.into()),
        );
        object = member.object().get_inner_expression();
    }
    let Expression::Identifier(id) = object else {
        return None;
    };
    if members.is_empty() {
        return None;
    }
    members.reverse();
    Some((id.name.as_str(), id.span.start, members.join("\0")))
}

/// A namespace consumes one segment. An alias renames it and keeps the suffix.
pub fn through(imported: &str, members: &str) -> String {
    if imported == "*" {
        members.to_owned()
    } else {
        format!("{imported}{SEPARATOR}{members}")
    }
}
