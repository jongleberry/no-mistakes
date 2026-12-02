use super::dockerfile_expand::{expand_ast_node, expand_param_value, ArgScope};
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
    defined_stages: FxHashSet<String>,
}

impl DockerfileState {
    pub(super) fn visit_instruction(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        match node.kind() {
            "arg_instruction" => self.handle_arg(node, ctx.source),
            "from_instruction" => self.handle_from(node, ctx),
            "copy_instruction" => self.handle_copy(node, ctx),
            "onbuild_instruction" => {
                let mut cursor = node.walk();
                for inner in node.named_children(&mut cursor) {
                    self.visit_instruction(inner, ctx);
                }
            }
            _ => {}
        }
    }

    fn handle_arg(&mut self, node: Node<'_>, source: &str) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = source[name_node.byte_range()].to_owned();
        let value = match node.child_by_field_name("default") {
            Some(default_node) => {
                let active = if self.in_stage {
                    &self.stage_args
                } else {
                    &self.global_args
                };
                expand_ast_node(default_node, source, active, None).ok()
            }
            None if self.in_stage => self.global_args.get(&name).cloned().flatten(),
            None => None,
        };
        if self.in_stage {
            self.stage_args.insert(name, value);
        } else {
            self.global_args.insert(name, value);
        }
    }

    fn handle_from(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut cursor = node.walk();
        if let Some(image_spec) = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "image_spec")
        {
            let line = image_spec.start_position().row + 1;
            match expand_ast_node(image_spec, ctx.source, &self.global_args, None) {
                Ok(image) => {
                    let trimmed = image.trim();
                    let lower = trimmed.to_ascii_lowercase();
                    if lower != "scratch" && !self.defined_stages.contains(&lower) {
                        evaluate_image(
                            ctx.rel,
                            line,
                            "`FROM`",
                            trimmed,
                            ctx.opts,
                            ctx.policy,
                            ctx.diagnostics,
                        );
                    }
                }
                Err(var) => ctx.diagnostics.unanalyzable(
                    ctx.policy,
                    finding(
                        ctx.rel,
                        line,
                        "unanalyzable",
                        format!(
                            "`FROM` image references unresolved build argument `${var}`; provide a static default or avoid dynamic base images."
                        ),
                    ),
                ),
            }
        }
        if let Some(alias_node) = node.child_by_field_name("as") {
            if let Ok(alias) = expand_ast_node(alias_node, ctx.source, &self.global_args, None) {
                let lower = alias.trim().to_ascii_lowercase();
                if !lower.is_empty() {
                    self.defined_stages.insert(lower);
                }
            }
        }
        self.in_stage = true;
        self.stage_args.clear();
    }

    fn handle_copy(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() != "param" {
                continue;
            }
            let Some(raw) = ctx.source[child.byte_range()].strip_prefix("--from=") else {
                continue;
            };
            let line = child.start_position().row + 1;
            let resolved =
                match expand_param_value(raw, &self.stage_args, Some(&self.global_args)) {
                    Ok(val) => val,
                    Err(var) => {
                        ctx.diagnostics.unanalyzable(
                            ctx.policy,
                            finding(
                                ctx.rel,
                                line,
                                "unanalyzable",
                                format!(
                                    "`COPY --from` references unresolved build argument `${var}`; cannot verify external image."
                                ),
                            ),
                        );
                        continue;
                    }
                };
            let trimmed = resolved.trim();
            let numeric_stage =
                !trimmed.is_empty() && trimmed.bytes().all(|byte| byte.is_ascii_digit());
            if !numeric_stage && !self.defined_stages.contains(&trimmed.to_ascii_lowercase()) {
                evaluate_image(
                    ctx.rel,
                    line,
                    "`COPY --from`",
                    trimmed,
                    ctx.opts,
                    ctx.policy,
                    ctx.diagnostics,
                );
            }
        }
    }
}
