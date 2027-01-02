//! Publish only module-level identities. Local reads still check for shadowing
//! against the lexical binding at the use site.
use super::QueueVisitor;
use crate::facts::class_fields::{Member, Owner};
use oxc_ast::ast::{
    Argument, Class, Declaration, ExportDefaultDeclarationKind, Expression, Program, Statement,
    VariableDeclarationKind,
};

impl<'a> QueueVisitor<'a> {
    pub(crate) fn visit_with_members(&mut self, program: &'a Program<'a>) {
        use oxc_ast_visit::Visit;
        self.index_members(program);
        self.visit_program(program);
        self.export_members(program);
        if self.queue_require || !self.queue_name_index.is_empty() {
            self.facts.class_fields.members.queue_factory_or_require = true;
        }
        // CommonJS publication omits values it cannot classify. A partial
        // export list cannot prove that every possible namespace key is safe.
        if let Some(scope) = self.scoping {
            if no_mistakes_ts_facts::commonjs::exports(program, scope)
                .iter()
                .any(|(_, value)| !self.is_builtin_non_queue_init(value))
            {
                self.facts.class_fields.members.unknown_commonjs = true;
            }
        }
    }
    fn index_members(&mut self, program: &'a Program<'a>) {
        if self.fields.ids.is_empty() {
            return;
        }
        let members = &mut self.facts.class_fields.members;
        for key in std::mem::take(&mut self.fields.ordinary) {
            members.fields.insert(key, Member::Other);
        }
        members.flows.extend(&self.fields.flows);
        for (index, fields) in self.fields.ids.iter().enumerate() {
            for (name, &id) in fields {
                if !self.fields.publish_calls.contains_key(&id)
                    && !self.fields.publish_only.contains(&id)
                {
                    members
                        .fields
                        .insert((index, name.clone()), Member::Candidate(id));
                }
            }
        }
        for stmt in &program.body {
            match stmt {
                Statement::ClassDeclaration(c) => self.register_class(c, false),
                Statement::ExportDeclaration(e) => {
                    if let Declaration::ClassDeclaration(c) = &e.declaration {
                        self.register_class(c, false);
                    }
                }
                Statement::ExportDefaultDeclaration(e) => {
                    if let ExportDefaultDeclarationKind::ClassDeclaration(c) = &e.declaration {
                        self.register_class(c, true);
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
        let members = &mut self.facts.class_fields.members;
        if let Some(id) = &class.id {
            if self
                .fields
                .owners
                .written(id.name.as_str(), id.symbol_id.get(), self.scoping)
            {
                members.values.insert(id.name.to_string(), Owner::Uncertain);
                if default {
                    members.values.insert("default".into(), Owner::Uncertain);
                }
                return;
            }
            members.classes.insert(id.name.to_string(), index);
        }
        if default {
            members.classes.insert("default".into(), index);
        }
    }

    fn export_members(&mut self, program: &Program<'_>) {
        if self.facts.exported_values.is_empty()
            && self.facts.default_export_alias.is_none()
            && self.facts.reexports.is_empty()
        {
            return;
        }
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
            for decl in &vars.declarations {
                let Some(id) = decl.id.get_binding_identifier() else {
                    continue;
                };
                let name = id.name.as_str();
                if !self.facts.exported_values.contains(name)
                    && self.facts.default_export_alias.as_deref() != Some(name)
                    && !self.facts.reexports.iter().any(|(_, local)| local == name)
                {
                    continue;
                }
                let owner = if vars.kind != VariableDeclarationKind::Const
                    || self
                        .fields
                        .owners
                        .written(name, id.symbol_id.get(), self.scoping)
                {
                    Some(Owner::Uncertain)
                } else {
                    decl.init.as_ref().and_then(|expr| self.instance(expr))
                };
                if let Some(owner) = owner {
                    self.facts
                        .class_fields
                        .members
                        .values
                        .insert(id.name.to_string(), owner);
                }
            }
        }
    }

    pub(super) fn note_worker_member(&mut self, index: usize, arguments: &[Argument<'_>]) {
        if let Some(Expression::StaticMemberExpression(member)) = arguments
            .first()
            .and_then(Argument::as_expression)
            .map(Expression::get_inner_expression)
        {
            if member.property.name == "name" {
                if let Some(id) = self
                    .fields
                    .receiver(&member.object)
                    .or_else(|| self.member_field(&member.object))
                {
                    self.facts.class_fields.members.workers.push((index, id));
                }
            }
        }
    }

    pub(super) fn note_namespace_fields(&mut self, class: &oxc_ast::ast::Class<'_>) {
        for element in &class.body.body {
            let oxc_ast::ast::ClassElement::PropertyDefinition(field) = element else {
                continue;
            };
            let Some(Expression::Identifier(id)) = &field.value else {
                continue;
            };
            if let (Some(name), Some(source)) = (
                field.key.static_name(),
                self.namespace_imports.get(id.name.as_str()),
            ) {
                self.facts.forwarding.namespace_aliases.push((
                    class.span,
                    format!("this.{}", name.as_str().unwrap_or_default()),
                    source.clone(),
                ));
            }
        }
    }
}
