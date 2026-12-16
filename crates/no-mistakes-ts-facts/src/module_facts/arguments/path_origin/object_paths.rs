use super::{PathOrigin, Projector};
use crate::fx::FxHashMap;
use oxc_ast::{
    ast::{Expression, IdentifierReference, ObjectPropertyKind, PropertyKey},
    AstKind,
};
use oxc_syntax::symbol::SymbolId;

impl<'a> Projector<'a, '_> {
    pub(in super::super) fn object_shape(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> (FxHashMap<String, PathOrigin>, bool) {
        self.project_object(expression, depth, |origin, _| origin)
    }

    // Keep any initializer evidence in the same map as its origin so a
    // spread or computed key replaces or invalidates both together.
    pub(in super::super) fn project_object<'b, T>(
        &mut self,
        expression: &'b Expression<'a>,
        depth: usize,
        project: fn(PathOrigin, &'b Expression<'a>) -> T,
    ) -> (FxHashMap<String, T>, bool) {
        self.project_keys(expression, depth, None, project)
    }

    // With a requested key, unknown means that key can be supplied.
    // A rest object can still have unknown properties unrelated to it.
    pub(super) fn project_keys<'b, T>(
        &mut self,
        expression: &'b Expression<'a>,
        depth: usize,
        requested: Option<&str>,
        project: fn(PathOrigin, &'b Expression<'a>) -> T,
    ) -> (FxHashMap<String, T>, bool) {
        let mut paths = FxHashMap::default();
        let mut unknown = false;
        if depth >= 16 || !self.take() {
            return (paths, true);
        }
        let object = match expression.get_inner_expression() {
            Expression::Identifier(id) => {
                let Some(init) = self.object_initializer(id, depth, requested) else {
                    return (paths, true);
                };
                return self.project_keys(init, depth + 1, requested, project);
            }
            Expression::ObjectExpression(object) => object,
            _ => return (paths, true),
        };
        if object.properties.len() > 32 {
            return (paths, true);
        }
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let (spread_paths, opaque) =
                        self.project_keys(&spread.argument, depth + 1, requested, project);
                    // An unknown spread may replace any earlier property.
                    if opaque
                        && !requested.is_some_and(|key| self.spread_excludes(&spread.argument, key))
                    {
                        paths.retain(|key, _| self.spread_excludes(&spread.argument, key));
                        unknown = true;
                    }
                    paths.extend(spread_paths);
                }
                ObjectPropertyKind::MethodProperty(_) => {
                    return (FxHashMap::default(), true);
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    let key = (!property.key.is_computed()
                        || (requested.is_some()
                            && matches!(property.key, PropertyKey::StringLiteral(_))))
                    .then(|| crate::ast::property_key_name(&property.key))
                    .flatten();
                    let Some(key) = key else {
                        paths.clear();
                        unknown = true;
                        continue;
                    };
                    // A computed ["__proto__"] is an own data key. Only the
                    // noncomputed form can change the object's prototype.
                    if key == "__proto__" && !property.key.is_computed() {
                        return (FxHashMap::default(), true);
                    }
                    if requested.is_some_and(|name| name != key) {
                        continue;
                    }
                    if key.contains('.') {
                        return (FxHashMap::default(), true);
                    }
                    let mut origin = self.origin(&property.value, depth + 1);
                    if object.span.start < self.call_offset
                        && origin.atoms().iter().any(|atom| atom.env.is_some())
                    {
                        origin = PathOrigin::unknown();
                    }
                    paths.insert(key.into_owned(), project(origin, &property.value));
                }
            }
        }
        (paths, unknown)
    }

    fn object_initializer(
        &mut self,
        id: &IdentifierReference<'a>,
        depth: usize,
        requested: Option<&str>,
    ) -> Option<&'a Expression<'a>> {
        let symbol = self.binding_symbol(id)?;
        if self.safe_uses(symbol, depth + 1) {
            return self.const_init(id);
        }
        requested?;
        let init = self.const_init(id)?;
        self.copied_defaults(symbol, init).then_some(init)
    }

    // Object spread copies own data properties without passing the original
    // reference. Restrict this exception to direct copies of closed literals.
    fn copied_defaults(&mut self, symbol: SymbolId, init: &Expression<'a>) -> bool {
        let Expression::ObjectExpression(object) = init.get_inner_expression() else {
            return false;
        };
        if self.exported.contains(&symbol.index())
            || object.properties.len() > 32
            || !object
                .properties
                .iter()
                .all(|p| matches!(p, ObjectPropertyKind::ObjectProperty(_)))
        {
            return false;
        }
        let semantic = self.semantic;
        let nodes = semantic.nodes();
        semantic
            .scoping()
            .get_resolved_references(symbol)
            .all(|reference| {
                let parent = nodes.parent_id(reference.node_id());
                self.take()
                    && matches!(nodes.kind(parent), AstKind::SpreadElement(_))
                    && matches!(nodes.parent_kind(parent), AstKind::ObjectExpression(_))
            })
    }
}
