use super::dockerfile_expand::{expand_ast_node, ArgScope, ArgValue, ExpandError, MAX_SCOPE_BYTES};
use super::dockerfile_param::{auto_platform_args, expand_param_value};
use super::options::CompiledOptions;
use super::policy::{evaluate_image, finding};
use crate::config::v2::Unanalyzable;
use crate::fx::FxHashSet;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use tree_sitter::Node;

pub(super) struct ScanCtx<'a> {
    pub(super) source: &'a str,
    pub(super) rel: &'a str,
    pub(super) opts: &'a CompiledOptions,
    pub(super) policy: Unanalyzable,
    pub(super) diagnostics: &'a mut AnalysisDiagnostics,
}

#[derive(Default)]
pub(super) struct DockerfileState {
    in_stage: bool,
    global_args: ArgScope,
    stage_args: ArgScope,
    scope_bytes: usize,
    budget_exceeded: bool,
    defined_stages: FxHashSet<String>,
    all_stages: FxHashSet<String>,
}

impl DockerfileState {
    pub(super) fn with_all_stages(all_stages: FxHashSet<String>) -> Self {
        let global_args = auto_platform_args();
        let scope_bytes = global_args.values().map(ArgValue::byte_len).sum();
        Self {
            global_args,
            scope_bytes,
            all_stages,
            ..Self::default()
        }
    }

    pub(super) fn visit_instruction(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut stack = vec![(node, false)];
        while let Some((curr, in_onbuild)) = stack.pop() {
            if self.budget_exceeded {
                return;
            }
            match curr.kind() {
                "arg_instruction" if !in_onbuild => self.handle_arg(curr, ctx),
                "from_instruction" if !in_onbuild => self.handle_from(curr, ctx),
                "copy_instruction" => self.handle_copy(curr, ctx, in_onbuild),
                "onbuild_instruction" => {
                    let mut cursor = curr.walk();
                    let children: Vec<_> = curr.named_children(&mut cursor).collect();
                    for inner in children.into_iter().rev() {
                        stack.push((inner, true));
                    }
                }
                _ => {}
            }
        }
    }

    fn report_budget(&mut self, line: usize, ctx: &mut ScanCtx<'_>) {
        if self.budget_exceeded {
            return;
        }
        self.budget_exceeded = true;
        let msg = "Dockerfile `ARG` expansion exceeded its size budget; simplify nested build arguments so this check can verify the file.";
        ctx.diagnostics
            .unanalyzable(ctx.policy, finding(ctx.rel, line, "unanalyzable", msg.to_owned()));
    }

    fn handle_arg(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = ctx.source[name_node.byte_range()].to_owned();
        let line = node.start_position().row + 1;
        let value = match node.child_by_field_name("default") {
            Some(default_node) => {
                let active = if self.in_stage { &self.stage_args } else { &self.global_args };
                match expand_ast_node(default_node, ctx.source, active, None) {
                    Ok(val) => ArgValue::Known(val),
                    Err(ExpandError::BudgetExceeded) => {
                        self.report_budget(line, ctx);
                        return;
                    }
                    Err(ExpandError::Unresolved(var)) => ArgValue::Unresolved(var),
                }
            }
            None => {
                let stage_val = self.in_stage.then(|| self.stage_args.get(&name)).flatten();
                stage_val
                    .or_else(|| self.global_args.get(&name))
                    .cloned()
                    .unwrap_or(ArgValue::Unset)
            }
        };
        let added = value.byte_len();
        let scope = if self.in_stage { &mut self.stage_args } else { &mut self.global_args };
        let replaced = scope.get(&name).map_or(0, ArgValue::byte_len);
        let next_bytes = self.scope_bytes.saturating_sub(replaced).saturating_add(added);
        if next_bytes > MAX_SCOPE_BYTES {
            self.report_budget(line, ctx);
            return;
        }
        self.scope_bytes = next_bytes;
        scope.insert(name, value);
    }

    fn handle_from(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut cursor = node.walk();
        if let Some(image_spec) = node.named_children(&mut cursor).find(|c| c.kind() == "image_spec")
        {
            let line = image_spec.start_position().row + 1;
            match expand_ast_node(image_spec, ctx.source, &self.global_args, None) {
                Ok(image) => {
                    let trimmed = image.trim();
                    let lower = trimmed.to_ascii_lowercase();
                    if lower != "scratch" && !self.defined_stages.contains(&lower) {
                        evaluate_image(ctx.rel, line, "`FROM`", trimmed, ctx.opts, ctx.policy, ctx.diagnostics);
                    }
                }
                Err(ExpandError::BudgetExceeded) => {
                    self.report_budget(line, ctx);
                    return;
                }
                Err(ExpandError::Unresolved(var)) => ctx.diagnostics.unanalyzable(
                    ctx.policy,
                    finding(
                        ctx.rel,
                        line,
                        "unanalyzable",
                        format!("`FROM` image references unresolved build argument `${var}`; provide a static default or avoid dynamic base images."),
                    ),
                ),
            }
        }
        if let Some(alias_node) = node.child_by_field_name("as") {
            if let Ok(alias) = expand_ast_node(alias_node, ctx.source, &self.global_args, None) {
                let lower = alias.trim().to_ascii_lowercase();
                if !lower.is_empty() {
                    self.defined_stages.insert(lower.clone());
                    self.all_stages.insert(lower);
                }
            }
        }
        self.in_stage = true;
        let cleared: usize = self.stage_args.values().map(ArgValue::byte_len).sum();
        self.scope_bytes = self.scope_bytes.saturating_sub(cleared);
        self.stage_args.clear();
    }

    fn handle_copy(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>, in_onbuild: bool) {
        let onbuild_args = in_onbuild.then(auto_platform_args);
        let (primary, fallback) = match &onbuild_args {
            Some(args) => (args, None),
            None => (&self.stage_args, Some(&self.global_args)),
        };
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() != "param" {
                continue;
            }
            let Some(raw) = ctx.source[child.byte_range()].strip_prefix("--from=") else {
                continue;
            };
            let line = child.start_position().row + 1;
            let resolved = match expand_param_value(raw, primary, fallback) {
                Ok(val) => val,
                Err(ExpandError::BudgetExceeded) => {
                    self.report_budget(line, ctx);
                    return;
                }
                Err(ExpandError::Unresolved(var)) => {
                    ctx.diagnostics.unanalyzable(
                        ctx.policy,
                        finding(
                            ctx.rel,
                            line,
                            "unanalyzable",
                            format!("`COPY --from` references unresolved build argument `${var}`; cannot verify external image."),
                        ),
                    );
                    continue;
                }
            };
            let trimmed = resolved.trim();
            let lower = trimmed.to_ascii_lowercase();
            let numeric_stage = !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit());
            let internal_stage = !in_onbuild
                && (self.defined_stages.contains(&lower) || self.all_stages.contains(&lower));
            if !numeric_stage && !internal_stage {
                evaluate_image(ctx.rel, line, "`COPY --from`", trimmed, ctx.opts, ctx.policy, ctx.diagnostics);
            }
        }
    }
}
