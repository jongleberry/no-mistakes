use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// The built-in `String.raw` tag: a fixed, well-known JS semantic (return
/// the raw template text unchanged) rather than an arbitrary function, so
/// its zero-interpolation output can be trusted to be its quasi text —
/// unless `String` itself is shadowed (e.g. a same-file helper's own
/// parameter named `String`), in which case `.raw` is a property access on
/// whatever arbitrary value that binding holds, not the real built-in,
/// matching how [`super::is_sql_tag`] already treats a shadowed `sql`.
pub(super) fn is_string_raw_tag(
    tag: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(tag) else {
        return false;
    };
    if member.property.name != "raw" {
        return false;
    }
    let Expression::Identifier(ident) = unwrap_ts_wrappers(&member.object) else {
        return false;
    };
    ident.name == "String" && !is_shadowed(ident.name.as_str())
}

/// Syntactic-only counterpart of [`is_string_raw_tag`]: whether `tag` is
/// spelled `String.raw`, regardless of whether `String` is shadowed. Used
/// once a tagged template's trust has already been settled — by
/// [`super::interpolating_untrusted_tag`], which does consult shadowing — to pick
/// which quasi form (raw or cooked) reflects what `String.raw`'s own
/// well-known semantics would actually produce.
pub fn is_string_raw_tag_spelling(tag: &Expression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(tag) else {
        return false;
    };
    member.property.name == "raw"
        && matches!(
            unwrap_ts_wrappers(&member.object),
            Expression::Identifier(ident) if ident.name == "String"
        )
}

pub(in crate::embedded) fn quasi_text<'a>(
    quasi: &oxc_ast::ast::TemplateElement<'a>,
    use_raw: bool,
) -> std::borrow::Cow<'a, str> {
    if use_raw {
        return std::borrow::Cow::Borrowed(quasi.value.raw.as_str());
    }
    no_mistakes_ts_facts::ast::template_quasi_text(quasi)
}
