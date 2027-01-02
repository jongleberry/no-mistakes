use super::{Expression, Owner, QueueVisitor, FIELD_ID};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::ObjectPropertyKind;

impl QueueVisitor<'_> {
    /// An unknown local receiver is a candidate only. Wait for module
    /// evidence before issuing diagnostics or retaining its policy checks.
    pub(super) fn unresolved_member(&mut self, base: &Expression<'_>, at: u32) -> u32 {
        let id = FIELD_ID | at;
        if !self.fields.maybe_imported.insert(id) {
            return id;
        }
        let imports = self.owner_imports(base);
        let members = &mut self.facts.class_fields.members;
        members.reads.insert(id, (Owner::Uncertain, None));
        if !imports.is_empty() {
            members.sources.insert(id, imports);
        }
        id
    }

    // Follow just the values that can supply the receiver. In particular,
    // an unrelated import in the same file is not evidence for a DOM call.
    fn owner_imports(&self, base: &Expression<'_>) -> Vec<String> {
        if self.facts.class_fields.members.runtime_queue_package
            || self.queue_require
            || (self.facts.imports.is_empty() && self.namespace_imports.is_empty())
        {
            return Vec::new();
        }
        let mut pending = vec![base];
        let mut seen = FxHashSet::default();
        let mut imports = Vec::new();
        while let Some(value) = pending.pop() {
            match value.get_inner_expression() {
                Expression::Identifier(id) => {
                    let name = id.name.as_str();
                    if let Some(binding) = self.lexical_binding(name, id.span.start) {
                        if seen.insert(binding.resolve_at) {
                            pending.extend(binding.init);
                            pending.extend(binding.destructuring.map(|(_, init)| init));
                            if let Some(Some(name)) =
                                self.fields.owners.mutable_patterns.get(&binding.resolve_at)
                            {
                                imports.push(name.clone());
                            }
                        }
                    } else if self.namespace_imports.contains_key(name)
                        || self.facts.imports.iter().any(|i| i.local == name)
                    {
                        imports.push(name.to_owned());
                    }
                }
                Expression::CallExpression(call) => pending.push(&call.callee),
                Expression::NewExpression(new) => pending.push(&new.callee),
                Expression::StaticMemberExpression(m) => pending.push(&m.object),
                Expression::ComputedMemberExpression(m) => pending.push(&m.object),
                Expression::ConditionalExpression(c) => {
                    pending.extend([&c.consequent, &c.alternate]);
                }
                Expression::ObjectExpression(obj) => {
                    for prop in &obj.properties {
                        match prop {
                            ObjectPropertyKind::ObjectProperty(p) => pending.push(&p.value),
                            ObjectPropertyKind::SpreadProperty(p) => pending.push(&p.argument),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        imports
    }
}
