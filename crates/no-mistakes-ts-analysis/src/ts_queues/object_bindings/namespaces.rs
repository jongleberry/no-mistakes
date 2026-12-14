use super::{ObjectBinding, ObjectBindings, Scope};
use oxc_ast::ast::{Declaration, ExportDeclaration, TSNamespaceDeclaration};
use rustc_hash::FxHashMap;

type NamespaceKey<'a> = Vec<(u32, &'a str)>;

#[derive(Default)]
pub(super) struct NamespaceTracker<'a> {
    stack: NamespaceKey<'a>,
    blocks: FxHashMap<NamespaceKey<'a>, Vec<Scope>>,
    exports: FxHashMap<NamespaceKey<'a>, Vec<(&'a str, u32)>>,
}

impl<'a> NamespaceTracker<'a> {
    pub(super) fn enter_decl(&mut self, parent_start: u32, decl: &'a TSNamespaceDeclaration<'a>) {
        self.stack.push((parent_start, decl.id.name.as_str()));
    }

    pub(super) fn leave_decl(&mut self) {
        self.stack.pop();
    }

    pub(super) fn enter_block(&mut self, scope: Scope) {
        if !self.stack.is_empty() {
            self.blocks
                .entry(self.stack.clone())
                .or_default()
                .push(scope);
        }
    }

    pub(super) fn record_export(&mut self, export: &'a ExportDeclaration<'a>) {
        if self.stack.is_empty() {
            return;
        }
        let Declaration::VariableDeclaration(decl) = &export.declaration else {
            return;
        };
        let exports = self.exports.entry(self.stack.clone()).or_default();
        let mut names = Vec::new();
        for declarator in &decl.declarations {
            super::visit::collect_names(&declarator.id, &mut names);
            exports.extend(names.drain(..).map(|name| (name, declarator.span.end)));
        }
    }

    pub(super) fn apply_masks(self, bindings: &mut ObjectBindings<'a>) {
        for (key, blocks) in self.blocks {
            if blocks.len() <= 1 {
                continue;
            }
            let Some(names) = self.exports.get(&key) else {
                continue;
            };
            for scope in blocks {
                for &(name, exported_at) in names {
                    bindings.insert(ObjectBinding {
                        name,
                        scope_start: scope.start,
                        scope_end: scope.end,
                        scope_depth: scope.depth,
                        bare_var: true,
                        exported_at: Some(exported_at),
                        visible_from: scope.start,
                        resolve_at: scope.start,
                        binding_span: None,
                        init: None,
                        destructuring: None,
                    });
                }
            }
        }
    }
}
