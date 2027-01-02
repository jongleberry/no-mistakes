use super::{LiteralSet, Result, ARRAY, REQUIRED};
use oxc_ast::ast::{TSLiteral, TSType};

pub(super) fn string<'a>(ty: &'a TSType<'a>) -> Option<&'a str> {
    let TSType::TSLiteralType(literal) = ty.without_parenthesized() else {
        return None;
    };
    let TSLiteral::StringLiteral(value) = &literal.literal else {
        return None;
    };
    value.value.as_str()
}

pub(super) fn literals(
    ty: &TSType<'_>,
    ignore_null: bool,
    ignore_undefined: bool,
    set: &mut LiteralSet,
) -> Result<()> {
    match ty.without_parenthesized() {
        TSType::TSUnionType(union) => union
            .types
            .iter()
            .try_for_each(|item| literals(item, ignore_null, ignore_undefined, set)),
        TSType::TSUndefinedKeyword(_) if ignore_undefined => Ok(()),
        TSType::TSNullKeyword(_) if ignore_null => Ok(()),
        TSType::TSArrayType(_) => Err(ARRAY),
        _ => {
            set.values.insert(string(ty).ok_or(REQUIRED)?.to_owned());
            Ok(())
        }
    }
}
