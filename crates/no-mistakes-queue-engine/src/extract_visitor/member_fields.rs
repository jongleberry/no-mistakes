use super::QueueVisitor;
use crate::class_fields::FIELD_ID;
use crate::extract_model::ProducerBinding;
use crate::facts::class_fields::Owner;
use oxc_ast::ast::*;
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(crate) fn visit_with_members(&mut self, program: &'a Program<'a>) {
        use oxc_ast_visit::Visit;
        self.index_members(program);
        self.visit_program(program);
        self.export_members(program);
    }
    pub(crate) fn index_members(&mut self, program: &'a Program<'a>) {
        let members = &mut self.facts.class_fields.members;
        members.flows.extend(&self.fields.flows);
        for (index, fields) in self.fields.ids.iter().enumerate() {
            for (name, &id) in fields {
                if !self.fields.publish_calls.contains_key(&id)
                    && !self.fields.reassigned.contains(&id)
                {
                    members.fields.insert((index, name.clone()), id);
                }
            }
        }
        for stmt in &program.body {
            match stmt {
                Statement::ClassDeclaration(c) => self.register_class(c, false),
                Statement::ExportDeclaration(e) => {
                    if let Declaration::ClassDeclaration(c) = &e.declaration {
                        self.register_class(c, false)
                    }
                }
                Statement::ExportDefaultDeclaration(e) => {
                    if let ExportDefaultDeclarationKind::ClassDeclaration(c) = &e.declaration {
                        self.register_class(c, true)
                    }
                }
                _ => {}
            }
        }
    }

    fn register_class(&mut self, class: &Class<'_>, default: bool) {
        let Some(&index) = self.fields.owners.indices.get(&class.span.start) else {
            return;
        };
        let classes = &mut self.facts.class_fields.members.classes;
        if let Some(id) = &class.id {
            if self.fields.owners.writes.contains(id.name.as_str()) {
                return;
            }
            classes.insert(id.name.to_string(), index);
        }
        if default {
            classes.insert("default".into(), index);
        }
    }

    pub(crate) fn export_members(&mut self, program: &Program<'_>) {
        for stmt in &program.body {
            let vars = match stmt {
                Statement::VariableDeclaration(vars) => vars.as_ref(),
                Statement::ExportDeclaration(e) => {
                    let Declaration::VariableDeclaration(vars) = &e.declaration else {
                        continue;
                    };
                    vars.as_ref()
                }
                Statement::ExportDefaultDeclaration(e) => {
                    if let Some(owner) = e
                        .declaration
                        .as_expression()
                        .and_then(|expr| self.instance(expr))
                    {
                        self.facts
                            .class_fields
                            .members
                            .values
                            .insert("default".into(), owner);
                    }
                    continue;
                }
                _ => continue,
            };
            if vars.kind != VariableDeclarationKind::Const {
                continue;
            }
            for decl in &vars.declarations {
                let Some(id) = decl.id.get_binding_identifier() else {
                    continue;
                };
                if self.fields.owners.writes.contains(id.name.as_str()) {
                    continue;
                }
                if let Some(owner) = decl.init.as_ref().and_then(|expr| self.instance(expr)) {
                    self.facts
                        .class_fields
                        .members
                        .values
                        .insert(id.name.to_string(), owner);
                }
            }
        }
    }

    fn instance(&mut self, expr: &Expression<'_>) -> Option<Owner> {
        match expr.get_inner_expression() {
            Expression::ObjectExpression(obj) => Some(Owner::Local(
                *self.fields.owners.indices.get(&obj.span.start)?,
                false,
            )),
            Expression::NewExpression(new) => self.owner(&new.callee, true),
            _ => None,
        }
    }

    fn owner(&mut self, expr: &Expression<'_>, construct: bool) -> Option<Owner> {
        let expr = expr.get_inner_expression();
        if let Expression::Identifier(id) = expr {
            let name = id.name.as_str();
            if self.fields.owners.writes.contains(name) {
                return None;
            }
            if let Some(binding) = self.lexical_binding(name, id.span.start) {
                if binding.scope_start == 0 {
                    if let Some(&index) = self.facts.class_fields.members.classes.get(name) {
                        return Some(Owner::Local(index, !construct));
                    }
                }
                if construct || self.object_bindings.is_mutated(binding.resolve_at) {
                    return None;
                }
                return self.instance(binding.init?);
            }
            if let Some(&index) = self.facts.class_fields.members.classes.get(name) {
                return Some(Owner::Local(index, !construct));
            }
            if self
                .facts
                .imports
                .iter()
                .any(|i| i.local == name && i.imported != "*")
            {
                return Some(Owner::Import(name.into(), construct));
            }
            return None;
        }
        if !construct && matches!(expr, Expression::NewExpression(_)) {
            return self.instance(expr);
        }
        let (key, source, export) = self.namespace_member(expr)?;
        self.facts
            .string_imports
            .insert(key.clone(), (source, export));
        Some(Owner::Import(key, construct))
    }

    pub(super) fn member_field(&mut self, expr: &Expression<'_>) -> Option<u32> {
        let Expression::StaticMemberExpression(m) = expr.get_inner_expression() else {
            return None;
        };
        let name = m.property.name.to_string();
        let owner = self.owner(&m.object, false)?;
        let members = &mut self.facts.class_fields.members;
        if let Owner::Local(index, is_static) = owner {
            let key = if is_static {
                format!("static {name}")
            } else {
                name
            };
            return members.fields.get(&(index, key)).copied();
        }
        let id = FIELD_ID | m.property.span().start;
        members.reads.insert(id, (owner, name));
        Some(id)
    }

    pub(super) fn potential_flow(&mut self, binding: &ProducerBinding, call: &CallExpression<'a>) {
        let ProducerBinding::Local(id) = binding else {
            return;
        };
        if !self.facts.class_fields.members.reads.contains_key(id) {
            return;
        }
        let start = self.facts.producers.len();
        crate::extract_record::record_flow(self, call, false);
        self.stamp_worker(start);
        let sites = self.facts.producers.split_off(start);
        self.facts
            .class_fields
            .members
            .flow_calls
            .insert(*id, sites);
    }
}
