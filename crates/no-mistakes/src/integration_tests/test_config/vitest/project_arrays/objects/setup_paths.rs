use super::super::Ctx;
use crate::integration_tests::test_config::jest::ast::root_dir::evaluate_file;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use oxc_ast::ast::Expression;

// Keep other dynamic forms, including path.resolve, on Vitest's existing
// fallback. A method named join or resolve on an arbitrary object is not enough.
pub(super) fn filename(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<String> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let loader = member.object.is_specific_id("require") && member.property.name == "resolve";
    let join = member.object.is_specific_id("path") && member.property.name == "join";
    if !loader && !join {
        return None;
    }
    let file = evaluate_file(value, &ctx.bindings)?;
    let path = std::path::Path::new(&file);
    if loader && !path.is_absolute() && !file.starts_with('.') {
        return Some(file);
    }
    Some(slash_path(&ctx.path.parent()?.join(path)))
}
