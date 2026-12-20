use super::super::shape::Shape;
use super::{Link, Links};
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, Expression,
    IdentifierReference,
};
use oxc_semantic::Scoping;

impl Links {
    pub fn pattern(
        &mut self,
        target: &AssignmentTarget<'_>,
        source: &Expression<'_>,
        scope: &Scoping,
    ) {
        let shape = self.shape(source, scope);
        Pattern {
            links: self,
            source,
            scope,
        }
        .select(target, shape, Link::Row);
    }
}

struct Pattern<'s, 'a> {
    links: &'s mut Links,
    source: &'s Expression<'a>,
    scope: &'s Scoping,
}

impl Pattern<'_, '_> {
    fn select(&mut self, target: &AssignmentTarget<'_>, shape: Shape, kind: Link) {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => self.bind(id, shape, kind),
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for item in array
                    .elements
                    .iter()
                    .filter_map(|e| e.as_assignment_target_maybe_default())
                {
                    self.item(item, shape.element());
                }
                if let Some(rest) = &array.rest {
                    self.select(&rest.target, shape, Link::Copy);
                }
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                            self.bind(&p.binding, shape.field(p.binding.name.as_str()), Link::Row);
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            let field = p
                                .name
                                .static_name()
                                .as_ref()
                                .and_then(|key| key.as_str())
                                .map(|key| shape.field(key))
                                .unwrap_or_default();
                            self.item(&p.binding, field);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    self.select(&rest.target, shape, Link::Copy);
                }
            }
            _ => {}
        }
    }

    fn item(&mut self, item: &AssignmentTargetMaybeDefault<'_>, shape: Shape) {
        let target = match item {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => &d.binding,
            _ => item.to_assignment_target(),
        };
        self.select(target, shape, Link::Row);
    }

    fn bind(&mut self, id: &IdentifierReference<'_>, shape: Shape, kind: Link) {
        if let Some(dest) = self.scope.get_reference(id.reference_id()).symbol_id() {
            if !shape.scalar() {
                self.links.connect(dest, self.source, kind, self.scope);
            }
            self.links.shapes.insert(dest, shape);
        }
    }
}
