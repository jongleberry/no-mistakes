//! Rollback decision and configured helper module matching.
use super::compile::RollbackHelperOption;
use no_mistakes_postgres_engine::explain_write_rollback::embedded::{
    EmbeddedExplainRollback, EnclosingRollbackHelper, RollbackStatus,
};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RollbackDecision {
    RolledBack,
    Committed,
    UnrolledBackInTx,
    Autocommit,
}

pub(super) fn rollback_decision(
    file: &str,
    ctx: Option<&EmbeddedExplainRollback>,
    rollback_helpers: &[RollbackHelperOption],
) -> RollbackDecision {
    let Some(ctx) = ctx else {
        return RollbackDecision::Autocommit;
    };
    for helper in &ctx.enclosing_helpers {
        if helper.executor_matches_callback
            && matches_configured_helper(file, helper, rollback_helpers)
        {
            return if helper.callback_status == RollbackStatus::Committed {
                RollbackDecision::Committed
            } else {
                RollbackDecision::RolledBack
            };
        }
    }
    if ctx.in_transaction {
        match ctx.post_status {
            RollbackStatus::RolledBack => RollbackDecision::RolledBack,
            RollbackStatus::Committed => RollbackDecision::Committed,
            RollbackStatus::Pending => RollbackDecision::UnrolledBackInTx,
        }
    } else if ctx.post_status == RollbackStatus::Committed {
        RollbackDecision::Committed
    } else {
        RollbackDecision::Autocommit
    }
}

fn matches_configured_helper(
    file: &str,
    helper: &EnclosingRollbackHelper,
    configured: &[RollbackHelperOption],
) -> bool {
    configured.iter().any(|opt| {
        opt.export == helper.export
            && opt.callback_argument == helper.callback_argument
            && module_matches(file, &helper.specifier, &opt.module)
    })
}

fn module_matches(file: &str, specifier: &str, configured_module: &str) -> bool {
    if !specifier.starts_with("./") && !specifier.starts_with("../") {
        return specifier == configured_module;
    }
    let parent = Path::new(file).parent().unwrap_or_else(|| Path::new(""));
    let mut parts: Vec<&str> = parent
        .to_str()
        .unwrap_or_default()
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    for seg in specifier.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    strip_module_ext(&parts.join("/")) == strip_module_ext(configured_module)
}

fn strip_module_ext(path: &str) -> &str {
    let stripped = [".tsx", ".ts", ".mts", ".cts", ".jsx", ".js", ".mjs", ".cjs"]
        .iter()
        .find_map(|ext| path.strip_suffix(ext))
        .unwrap_or(path);
    stripped.strip_suffix("/index").unwrap_or(stripped)
}
