use super::super::{string_arg, string_expr, syntax};
use super::{execution::sites, Bun};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;

impl Bun {
    pub(super) fn collect_loads(&mut self, semantic: &Semantic<'_>) {
        let nodes = semantic.nodes();
        for node in nodes.iter() {
            if let AstKind::ImportExpression(import) = node.kind() {
                if let Some(name) = super::references::isolated_export(semantic, node.id()) {
                    self.isolated_exports.insert(import.span.start, name);
                }
                let starts: Vec<_> = sites(semantic, node.id(), import.span.start)
                    .into_iter()
                    .filter(|s| !s.expanded)
                    .collect();
                if starts.iter().any(|s| s.scope.is_none()) {
                    self.eager.insert(import.span.start);
                }
                if !self.registrations.is_empty() && !starts.is_empty() {
                    if let Some(name) = string_expr(&import.source) {
                        self.loads.extend(
                            starts
                                .iter()
                                .map(|s| (name.clone(), s.position.clone(), s.uncertain)),
                        );
                    }
                    self.direct.insert(
                        import.span.start,
                        starts.into_iter().map(|s| s.position).collect(),
                    );
                }
            } else if let AstKind::CallExpression(call) = node.kind() {
                if self.registrations.is_empty() || !syntax::is_require(&call.callee) {
                    continue;
                }
                if let Some(name) = call.arguments.first().and_then(string_arg) {
                    self.loads.extend(
                        sites(semantic, node.id(), call.span.start)
                            .into_iter()
                            .filter(|s| !s.expanded)
                            .map(|s| (name.clone(), s.position, s.uncertain)),
                    );
                }
            }
        }
    }
}
