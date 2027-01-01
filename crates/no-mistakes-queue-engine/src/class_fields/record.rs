//! Records what gives each field its value.
use super::{field_name, ClassFields, Field, Source};
use no_mistakes_ts_facts::ast::computed_property_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, Expression, TSType};
use oxc_span::GetSpan;

impl<'a> ClassFields<'a> {
    /// Records a write to `this.<field>`, also from a destructuring target.
    pub fn write_target(&mut self, target: &AssignmentTarget<'_>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.owners.writes.insert(id.name.to_string());
        }
        let (object, name) = match target {
            AssignmentTarget::StaticMemberExpression(member) => {
                (&member.object, member.property.name.to_string())
            }
            AssignmentTarget::PrivateFieldExpression(member) => {
                (&member.object, format!("#{}", member.field.name))
            }
            AssignmentTarget::ComputedMemberExpression(member) => {
                let Some(name) = computed_property_name(member) else {
                    self.note_computed_write(&member.object);
                    return;
                };
                (&member.object, name.into_owned())
            }
            _ => return,
        };
        if let Expression::Identifier(id) = unwrap_ts_wrappers(object) {
            self.owners.writes.insert(id.name.to_string());
        }
        if !matches!(unwrap_ts_wrappers(object), Expression::ThisExpression(_)) {
            return;
        }
        let Some(frame) = self.frame() else {
            return;
        };
        let start = target.span().start;
        let pending = self.pending.filter(|(at, _, _)| *at == start);
        let field = self.classes[frame.class]
            .entry(field_name(name, frame.is_static))
            .or_insert_with(|| Field {
                start,
                ..Field::default()
            });
        field.sources.push(Source {
            value: pending.map(|(_, value, _)| value),
            direct: frame.in_constructor && pending.is_some_and(|(_, _, assign)| assign),
        });
    }

    /// `this[key] = value` can set any field of the class.
    fn note_computed_write(&mut self, object: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(object) {
            self.owners.writes.insert(id.name.to_string());
        }
        if !matches!(unwrap_ts_wrappers(object), Expression::ThisExpression(_)) {
            return;
        }
        if let Some(frame) = self.frame() {
            self.computed_writes.insert((frame.class, frame.is_static));
        }
    }

    pub(super) fn declare(
        &mut self,
        name: String,
        start: u32,
        annotation: Option<&'a TSType<'a>>,
        source: Option<Source<'a>>,
    ) {
        let Some(&class) = self.open.last() else {
            return;
        };
        let field = self.classes[class].entry(name).or_insert_with(|| Field {
            start,
            ..Field::default()
        });
        field.annotation = field.annotation.or(annotation);
        field.sources.extend(source);
    }

    pub(super) fn note_annotation(&mut self, kind: oxc_ast::ast_kind::AstKind<'a>) {
        use oxc_ast::ast_kind::AstKind;
        match kind {
            AstKind::VariableDeclarator(decl) if decl.id.get_binding_identifier().is_some() => {
                if let Some(ty) = &decl.type_annotation {
                    self.annotations
                        .push((decl.span.end.saturating_sub(1), &ty.type_annotation));
                }
            }
            AstKind::FormalParameter(param) => {
                if let (Some(id), Some(ty)) = (
                    param.pattern.get_binding_identifier(),
                    &param.type_annotation,
                ) {
                    self.annotations.push((id.span.start, &ty.type_annotation));
                }
            }
            _ => {}
        }
    }
}
