use super::dockerfile_expand::{expand_ast_node, push_bounded, ArgScope, ArgValue, ExpandError, MAX_SCOPE_BYTES};
use super::dockerfile_param::{auto_build_args, expand_param_value, strip_line_continuations};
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
    scope_bytes: usize,
    arg_budget_exceeded: bool,
    defined_stages: FxHashSet<String>,
    all_stages: FxHashSet<String>,
}

impl DockerfileState {
    pub(super) fn with_all_stages(all_stages: FxHashSet<String>) -> Self {
        let global_args = auto_build_args();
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
            match curr.kind() {
                "arg_instruction" if !in_onbuild && !self.in_stage && !self.arg_budget_exceeded => {
                    self.handle_arg(curr, ctx);
                }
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

    fn exhaust_arg_budget(&mut self, line: usize, ctx: &mut ScanCtx<'_>) {
        self.arg_budget_exceeded = true;
        self.global_args.clear();
        self.scope_bytes = 0;
        report_budget(line, "Dockerfile `ARG` expansion", ctx);
    }

    fn handle_arg(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut cursor = node.walk();
        for pair in node.named_children(&mut cursor) {
            if pair.kind() == "arg_pair" && !self.arg_budget_exceeded {
                self.handle_arg_pair(pair, ctx);
            }
        }
    }

    fn handle_arg_pair(&mut self, pair: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let Some(name_node) = pair.child_by_field_name("name") else {
            return;
        };
        let name = ctx.source[name_node.byte_range()].to_owned();
        let line = pair.start_position().row + 1;
        let mut cursor = pair.walk();
        let defaults: Vec<_> = pair.children_by_field_name("default", &mut cursor).collect();
        let value = if defaults.is_empty() {
            let has_eq = pair
                .children(&mut pair.walk())
                .any(|ch| !ch.is_named() && &ctx.source[ch.byte_range()] == "=");
            if has_eq {
                ArgValue::Known(String::new())
            } else {
                self.global_args.get(&name).cloned().unwrap_or(ArgValue::Unset)
            }
        } else {
            let mut out = String::new();
            let res = defaults.into_iter().try_for_each(|node| {
                expand_ast_node(node, ctx.source, &self.global_args, None)
                    .and_then(|s| push_bounded(&mut out, &s))
            });
            match res {
                Ok(()) => ArgValue::Known(out),
                Err(ExpandError::BudgetExceeded) => return self.exhaust_arg_budget(line, ctx),
                Err(ExpandError::Unresolved(var)) => ArgValue::Unresolved(var),
            }
        };
        let added = value.byte_len();
        let replaced = self.global_args.get(&name).map_or(0, ArgValue::byte_len);
        let next_bytes = self.scope_bytes.saturating_sub(replaced).saturating_add(added);
        if next_bytes > MAX_SCOPE_BYTES {
            return self.exhaust_arg_budget(line, ctx);
        }
        self.scope_bytes = next_bytes;
        self.global_args.insert(name, value);
    }

    fn handle_from(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut cursor = node.walk();
        if let Some(image_spec) = node.named_children(&mut cursor).find(|c| c.kind() == "image_spec")
        {
            self.check_from_image(node.start_position().row + 1, image_spec, ctx);
        }
        if let Some(alias_node) = node.child_by_field_name("as") {
            let alias = ctx.source[alias_node.byte_range()].trim().to_ascii_lowercase();
            if self.all_stages.contains(&alias) {
                self.defined_stages.insert(alias);
            }
        }
        self.in_stage = true;
    }

    fn check_from_image(&mut self, line: usize, image_spec: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let dynamic = ctx.source[image_spec.byte_range()].contains('$');
        if dynamic && self.arg_budget_exceeded {
            ctx.diagnostics.unanalyzable(ctx.policy, finding(ctx.rel, line, "unanalyzable",
                "`FROM` cannot resolve build arguments after Dockerfile `ARG` expansion exceeded its size budget.".to_owned()));
            return;
        }
        match expand_ast_node(image_spec, ctx.source, &self.global_args, None) {
            Ok(image) => {
                let trimmed = image.trim();
                let lower = trimmed.to_ascii_lowercase();
                if lower != "scratch" && !self.defined_stages.contains(&lower) {
                    evaluate_image(ctx.rel, line, "`FROM`", trimmed, ctx.opts, ctx.policy, ctx.diagnostics);
                }
            }
            Err(ExpandError::BudgetExceeded) if dynamic => self.exhaust_arg_budget(line, ctx),
            Err(ExpandError::BudgetExceeded) => report_budget(line, "`FROM` image expansion", ctx),
            Err(ExpandError::Unresolved(var)) => ctx.diagnostics.unanalyzable(ctx.policy, finding(
                ctx.rel, line, "unanalyzable",
                format!("`FROM` image references unresolved build argument `${var}`; provide a static default or avoid dynamic base images."),
            )),
        }
    }

    fn handle_copy(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>, in_onbuild: bool) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() != "param" {
                continue;
            }
            let Some(raw) = ctx.source[child.byte_range()].strip_prefix("--from=") else {
                continue;
            };
            let line = child.start_position().row + 1;
            let raw = strip_line_continuations(raw);
            if raw.contains('$') {
                ctx.diagnostics.unanalyzable(ctx.policy, finding(ctx.rel, line, "unanalyzable",
                    "`COPY --from` does not support variable expansion; use a literal stage name defined by `FROM`.".to_owned()));
                continue;
            }
            let Ok(resolved) = expand_param_value(&raw, &ArgScope::default(), None) else {
                report_budget(line, "`COPY --from` image decoding", ctx);
                continue;
            };
            let trimmed = resolved.trim();
            let lower = trimmed.to_ascii_lowercase();
            if trimmed.parse::<i64>().is_ok() || (!in_onbuild && self.all_stages.contains(&lower)) {
                continue;
            }
            if in_onbuild && is_stage_name(&lower) {
                ctx.diagnostics.unanalyzable(ctx.policy, finding(ctx.rel, line, "unanalyzable",
                    format!("`ONBUILD COPY --from` source `{trimmed}` may resolve to a downstream stage; use a qualified external image reference.")));
            } else {
                evaluate_image(ctx.rel, line, "`COPY --from`", trimmed, ctx.opts, ctx.policy, ctx.diagnostics);
            }
        }
    }
}

fn report_budget(line: usize, op: &str, ctx: &mut ScanCtx<'_>) {
    let msg = format!("{op} exceeded its size budget; simplify the image reference or build arguments.");
    ctx.diagnostics.unanalyzable(ctx.policy, finding(ctx.rel, line, "unanalyzable", msg));
}

fn is_stage_name(lower: &str) -> bool {
    let mut bytes = lower.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}
