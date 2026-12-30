use super::Lowerer;
use crate::navigation::ir::{
    Class as Lowered, ClassId, Expr, ExprId, Member, MemberKind, Text, MODULE,
};
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{
    Class, ClassElement, Expression, MethodDefinition, MethodDefinitionKind, PropertyKey,
    TSTypeAnnotation,
};
use oxc_ast_visit::Visit;

impl<'a> Lowerer<'_> {
    pub(super) fn class(&mut self, class: &Class<'a>) -> ExprId {
        let heritage = class
            .heritage
            .as_ref()
            .map(|heritage| self.expression(&heritage.expression));
        let id = self.file.classes.len() as ClassId;
        self.file.classes.push(Lowered {
            heritage,
            nested: self.context.function != MODULE,
            ..Lowered::default()
        });
        self.in_scope(|lowerer| {
            lowerer.context.class = Some(id);
            if let Some(name) = &class.id {
                let itself = lowerer.push(Expr::Class(id));
                lowerer.declare(lowerer.context.scope, name.name.as_str(), Some(itself));
            }
            for is_static in [false, true] {
                let fields =
                    lowerer.in_function(true, |lowerer| lowerer.fields(id, class, is_static));
                let lowered = &mut lowerer.file.classes[id as usize];
                if is_static {
                    lowered.statics = fields;
                } else {
                    lowered.instance = fields;
                }
            }
            for element in &class.body.body {
                if let ClassElement::MethodDefinition(method) = element {
                    lowerer.method(id, method);
                }
            }
        });
        self.push(Expr::Class(id))
    }

    fn fields(&mut self, id: ClassId, class: &Class<'a>, is_static: bool) {
        for element in &class.body.body {
            match element {
                ClassElement::PropertyDefinition(field) if field.r#static == is_static => {
                    self.field(
                        id,
                        &field.key,
                        field.value.as_ref(),
                        field.type_annotation.as_deref(),
                        field.optional,
                    );
                }
                ClassElement::AccessorProperty(field) if field.r#static == is_static => {
                    self.field(
                        id,
                        &field.key,
                        field.value.as_ref(),
                        field.type_annotation.as_deref(),
                        false,
                    );
                }
                ClassElement::StaticBlock(block) if is_static => {
                    self.visit_statements(&block.body);
                }
                _ => {}
            }
        }
    }

    fn field(
        &mut self,
        id: ClassId,
        key: &PropertyKey<'a>,
        value: Option<&Expression<'a>>,
        annotation: Option<&TSTypeAnnotation<'a>>,
        optional: bool,
    ) {
        let name = self.member_name(key);
        if let Some(value) = value {
            let value = self.expression(value);
            let this = self.push(Expr::This(self.context.this));
            self.effect(Expr::Assign(this, name, value));
        }
        let target = annotation.and_then(|target| self.type_name(&target.type_annotation));
        if let Some(target) = target {
            self.file.classes[id as usize]
                .field_types
                .push((name, target, optional));
        }
    }

    fn method(&mut self, id: ClassId, method: &MethodDefinition<'a>) {
        let Some(value) = self.function(&method.value) else {
            return;
        };
        let Expr::Function(function) = self.file.expressions[value as usize] else {
            return;
        };
        let kind = match method.kind {
            MethodDefinitionKind::Constructor => {
                self.file.classes[id as usize].constructor = Some(function);
                return;
            }
            MethodDefinitionKind::Method => MemberKind::Method,
            MethodDefinitionKind::Get => MemberKind::Getter,
            MethodDefinitionKind::Set => MemberKind::Setter,
        };
        let name = self.member_name(&method.key);
        self.file.classes[id as usize].members.push(Member {
            name,
            function,
            is_static: method.r#static,
            kind,
        });
    }

    fn member_name(&mut self, key: &PropertyKey<'a>) -> Text {
        if let PropertyKey::PrivateIdentifier(name) = key {
            return self.text(&format!("#{}", name.name));
        }
        static_property_key_name(key).map_or(Text::ANY_MEMBER, |name| self.text(&name))
    }
}
