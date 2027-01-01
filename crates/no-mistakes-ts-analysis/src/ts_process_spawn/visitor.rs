use super::bun::{resolve_bun_callee, BunCallee};
use super::calls::{bun_spawn, named_call};
use super::context::SpawnContext;
use super::shell_tag::{bun_template, extract_bun_shell_chain};
use super::web_server::extract_web_server;
use super::SpawnEdge;
use oxc_ast::ast::{CallExpression, ObjectProperty, PropertyKey, TaggedTemplateExpression};
use oxc_ast_visit::{walk, Visit};

pub(super) struct SpawnVisitor<'s> {
    pub(super) ctx: SpawnContext<'s>,
    /// Templates already read with the `.cwd()` of their chain.
    pub(super) chained: Vec<u32>,
    pub(super) pending: Vec<super::PendingShell>,
    pub(super) edges: Vec<SpawnEdge>,
}

impl<'a> Visit<'a> for SpawnVisitor<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let semantic = self.ctx.semantic;
        self.ctx.at.set(call.span.start);
        if let Some((tagged, cwd)) = extract_bun_shell_chain(call, semantic) {
            // The outer call of a chain comes first and sees every `.cwd()`.
            if !self.chained.contains(&tagged.span.start) {
                self.chained.push(tagged.span.start);
                self.template(tagged, cwd.as_deref(), call.span.start);
            }
        } else if resolve_bun_callee(semantic, &call.callee, 0) == Some(BunCallee::Spawn) {
            bun_spawn(call, &self.ctx, &mut self.edges);
        } else {
            named_call(call, &self.ctx, &mut self.edges);
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        if !self.chained.contains(&tagged.span.start) {
            self.template(tagged, None, tagged.span.start);
        }
        walk::walk_tagged_template_expression(self, tagged);
    }

    fn visit_object_property(&mut self, property: &ObjectProperty<'a>) {
        if matches!(&property.key, PropertyKey::StaticIdentifier(id) if id.name.as_str() == "webServer")
        {
            self.ctx.at.set(property.span.start);
            extract_web_server(&property.value, &self.ctx, &mut self.edges);
        }
        walk::walk_object_property(self, property);
    }
}

impl SpawnVisitor<'_> {
    fn template(&mut self, tagged: &TaggedTemplateExpression<'_>, cwd: Option<&str>, offset: u32) {
        self.ctx.at.set(offset);
        if resolve_bun_callee(self.ctx.semantic, &tagged.tag, 0) == Some(BunCallee::Shell) {
            bun_template(&tagged.quasi, cwd, offset, &self.ctx, &mut self.edges);
        } else if let Some((source, name)) =
            super::shell_tag::imported_tag(self.ctx.semantic, &tagged.tag)
        {
            // Keep speculative commands separate until graph resolution proves the tag.
            let mut candidates = Vec::new();
            let start = self.ctx.gaps.borrow().len();
            bun_template(&tagged.quasi, cwd, offset, &self.ctx, &mut candidates);
            let gaps = self.ctx.gaps.borrow_mut().split_off(start);
            if !candidates.is_empty() || !gaps.is_empty() {
                self.pending.push(super::PendingShell {
                    source,
                    name,
                    edges: candidates,
                    gaps,
                });
            }
        }
    }
}
