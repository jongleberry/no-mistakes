use super::super::shape::Shape;
use super::{Link, Links};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, AssignmentTarget, AssignmentTargetMaybeDefault,
    AssignmentTargetProperty, Expression, IdentifierReference,
};
use oxc_semantic::Scoping;

impl Links {
    pub fn record_object_pattern(
        &mut self,
        pattern: &oxc_ast::ast::ObjectPattern<'_>,
        expr: &Expression<'_>,
        scope: &Scoping,
    ) {
        let object = self.shape(expr, scope);
        if let Some(rest) = &pattern.rest {
            for id in rest.argument.get_binding_identifiers() {
                if let Some(dest) = id.symbol_id.get() {
                    self.connect(dest, expr, Link::Copy, scope);
                    self.shapes.insert(dest, object.clone());
                }
            }
        }
        for prop in &pattern.properties {
            let name = (!prop.key.is_computed()).then(|| prop.key.static_name()).flatten();
            let field = name.as_ref().and_then(|k| k.as_str()).map(|k| object.field(k)).unwrap_or_default();
            for id in prop.value.get_binding_identifiers() {
                let Some(dest) = id.symbol_id.get() else { continue };
                let shape = field.binding(&prop.value, dest);
                if !shape.scalar() {
                    self.connect(dest, expr, Link::Row, scope);
                }
                self.shapes.insert(dest, shape);
            }
        }
    }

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
            direct: true,
        }
        .select(target, shape, Link::Row);
    }
}

struct Pattern<'s, 'a> {
    links: &'s mut Links,
    source: &'s Expression<'a>,
    scope: &'s Scoping,
    direct: bool,
}

impl<'a> Pattern<'_, 'a> {
    fn nested(&mut self) -> Pattern<'_, 'a> {
        Pattern {
            links: self.links,
            source: self.source,
            scope: self.scope,
            direct: false,
        }
    }

    fn empty_slot(&self, index: usize) -> bool {
        if !self.direct {
            return false;
        }
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(self.source) else {
            return false;
        };
        !array
            .elements
            .iter()
            .take(index + 1)
            .any(|element| matches!(element, ArrayExpressionElement::SpreadElement(_)))
            && matches!(
                array.elements.get(index),
                None | Some(ArrayExpressionElement::Elision(_))
            )
    }

    fn empty_object(&self, key: &str) -> bool {
        if !self.direct {
            return false;
        }
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(self.source) else {
            return false;
        };
        object.properties.is_empty()
            && !matches!(
                key,
                "__proto__"
                    | "constructor"
                    | "hasOwnProperty"
                    | "isPrototypeOf"
                    | "propertyIsEnumerable"
                    | "toLocaleString"
                    | "toString"
                    | "valueOf"
                    | "__defineGetter__"
                    | "__defineSetter__"
                    | "__lookupGetter__"
                    | "__lookupSetter__"
            )
    }

    fn select(&mut self, target: &AssignmentTarget<'_>, shape: Shape, kind: Link) {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => self.bind(id, shape, kind),
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for (index, item) in array.elements.iter().enumerate() {
                    if let Some(item) = item.as_assignment_target_maybe_default() {
                        self.item(item, shape.element(), self.empty_slot(index));
                    }
                }
                if let Some(rest) = &array.rest {
                    self.nested().select(&rest.target, shape, Link::Copy);
                }
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                            let key = p.binding.name.as_str();
                            let omitted = p.init.is_some() && self.empty_object(key);
                            if !omitted {
                                self.bind(&p.binding, shape.field(key), Link::Row);
                            }
                            if let Some(init) = &p.init {
                                let default_shape = self.links.shape(init, self.scope);
                                Pattern {
                                    links: self.links,
                                    source: init,
                                    scope: self.scope,
                                    direct: true,
                                }
                                .bind(&p.binding, default_shape, Link::Alias);
                            }
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            let name = p.name.static_name();
                            let key = name.as_ref().and_then(|key| key.as_str());
                            let field = key.map(|key| shape.field(key)).unwrap_or_default();
                            let omitted = key.is_some_and(|key| self.empty_object(key));
                            self.item(&p.binding, field, omitted);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    self.nested().select(&rest.target, shape, Link::Copy);
                }
            }
            _ => {}
        }
    }

    fn item(&mut self, item: &AssignmentTargetMaybeDefault<'_>, shape: Shape, omitted: bool) {
        match item {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => {
                if !omitted {
                    self.nested().select(&d.binding, shape, Link::Row);
                }
                let default_shape = self.links.shape(&d.init, self.scope);
                Pattern {
                    links: self.links,
                    source: &d.init,
                    scope: self.scope,
                    direct: true,
                }
                .select(&d.binding, default_shape, Link::Alias);
            }
            _ => self
                .nested()
                .select(item.to_assignment_target(), shape, Link::Row),
        }
    }

    fn bind(&mut self, id: &IdentifierReference<'_>, shape: Shape, kind: Link) {
        if let Some(dest) = self.scope.get_reference(id.reference_id()).symbol_id() {
            if !shape.scalar() {
                self.links.connect(dest, self.source, kind, self.scope);
            }
            let shape = match self.links.shapes.remove(&dest) {
                Some(prev) => prev.common(shape),
                None => shape,
            };
            self.links.shapes.insert(dest, shape);
        }
    }
}
