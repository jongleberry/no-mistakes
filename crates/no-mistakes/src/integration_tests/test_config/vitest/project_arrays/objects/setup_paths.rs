use super::super::Ctx;
use crate::integration_tests::test_config::jest::ast::root_dir::evaluate_file;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use oxc_ast::ast::Expression;

// Resolved filenames are relative to the config, even with a different test root.
pub(super) fn filename(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<String> {
    let file = evaluate_file(value, &ctx.bindings)?;
    let path = std::path::Path::new(&file);
    if !path.is_absolute()
        && !file.starts_with('.')
        && matches!(value, Expression::CallExpression(call)
        if matches!(&call.callee, Expression::StaticMemberExpression(member) if member.object.is_specific_id("require")))
    {
        return Some(file);
    }
    Some(slash_path(&ctx.path.parent()?.join(path)))
}
