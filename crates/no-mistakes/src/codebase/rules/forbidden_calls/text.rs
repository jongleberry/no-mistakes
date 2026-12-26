use super::config::Target;

/// The rule cannot name the replacement; only a configured `message` can.
pub(super) fn next_step(target: &str) -> &'static str {
    if target.starts_with("unknown call (C# ") {
        "; use a concrete receiver and check the configured project references"
    } else if target.starts_with("unknown call (Rust ") {
        "; use a concrete receiver or a direct path to a configured workspace declaration"
    } else if target.starts_with("unknown") {
        "; call a statically imported function with literal arguments so the rule can check it"
    } else {
        "; use its replacement, or exclude this file in the rule"
    }
}

pub(super) fn describe_target(selector: &Target) -> String {
    match selector {
        Target::Global(selector) => format!("global `{}`", selector.global),
        Target::Exact(selector) => format!("exact `{}`", selector.exact),
        Target::Terminal(selector) => format!("terminal `{}`", selector.terminal),
        Target::ModuleExport(selector) => format!(
            "module export `{}#{}`",
            selector.module_export.module, selector.module_export.export
        ),
        Target::Function(selector) => format!(
            "repository function `{}#{}`",
            selector.function.file, selector.function.symbol
        ),
    }
}
