use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::ast::{js_literal, property_key_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, ChainElement, Expression, IdentifierReference, ObjectExpression,
    ObjectPropertyKind, Program, Statement, VariableDeclaration, VariableDeclarationKind,
};
use std::borrow::Cow;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Binding {
    Local(u32),
    Unresolved(String),
    /// A property of the object literal that a binding was given.
    Property(Box<Binding>, String),
}

impl Binding {
    pub(super) fn property(self, name: &str) -> Self {
        Self::Property(Box::new(self), name.to_string())
    }
}

// The flag distinguishes a fragment value from a function returning one.
pub(super) type Key = (bool, Binding);

/// `root`, `root()`, or a property of either, such as `root.paging.filter`.
pub(super) struct Read<'e, 'a> {
    root: &'e IdentifierReference<'a>,
    called: bool,
    /// The property names, last one first.
    path: Vec<Cow<'e, str>>,
}

impl<'e, 'a> Read<'e, 'a> {
    pub(super) fn of(expr: &'e Expression<'a>) -> Option<Self> {
        let mut path = Vec::new();
        let mut expr = unwrap_ts_wrappers(expr);
        loop {
            let (object, name) = match expr {
                Expression::Identifier(root) => {
                    return Some(Self {
                        root,
                        called: false,
                        path,
                    })
                }
                Expression::CallExpression(call) => {
                    let Expression::Identifier(root) = unwrap_ts_wrappers(&call.callee) else {
                        return None;
                    };
                    return Some(Self {
                        root,
                        called: true,
                        path,
                    });
                }
                Expression::StaticMemberExpression(member) => {
                    (&member.object, member.property.name.as_str().into())
                }
                Expression::ComputedMemberExpression(member) => match &member.expression {
                    Expression::StringLiteral(key) => (&member.object, js_literal(key)),
                    _ => return None,
                },
                Expression::ChainExpression(chain) => match &chain.expression {
                    ChainElement::StaticMemberExpression(member) => {
                        (&member.object, member.property.name.as_str().into())
                    }
                    _ => return None,
                },
                _ => return None,
            };
            path.push(name);
            expr = unwrap_ts_wrappers(object);
        }
    }
}

/// Whether a spread that comes after the property may replace it.
pub(super) fn may_be_replaced(object: &ObjectExpression<'_>, index: usize) -> bool {
    let mut later = object.properties.iter().skip(index + 1);
    later.any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_)))
}

/// The value that `{ name: value }.name` reads, unless a spread replaces it.
pub(super) fn read_in_place<'e, 'a>(expr: &'e Expression<'a>) -> Option<&'e Expression<'a>> {
    let Expression::StaticMemberExpression(member) = expr else {
        return None;
    };
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    object
        .properties
        .iter()
        .rev()
        .find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => property_key_name(&property.key)
                .is_some_and(|name| name == member.property.name.as_str())
                .then_some(&property.value),
            _ => None,
        })
}

/// A number, text or boolean literal.
fn is_plain_literal(init: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(init),
        Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
    )
}

#[derive(Default)]
pub(in crate::embedded::tags) struct FragmentBindings {
    pub(super) offsets: FxHashMap<u32, u32>,
    pub(super) keys: FxHashSet<Key>,
    /// `const` names of a number, text or boolean, which is never a fragment.
    pub(super) plain: FxHashSet<Binding>,
    /// Imported names. What they hold is not known.
    pub(super) imported: FxHashSet<Binding>,
}

impl FragmentBindings {
    pub(super) fn binding(&self, name: &str, at: u32) -> Binding {
        self.offsets.get(&at).map_or_else(
            || Binding::Unresolved(name.to_string()),
            |offset| Binding::Local(*offset),
        )
    }

    pub(super) fn declaration(&self, at: u32) -> Binding {
        Binding::Local(self.offsets.get(&at).copied().unwrap_or(at))
    }

    pub(super) fn key(&self, read: &Read<'_, '_>) -> Key {
        let root = self.binding(read.root.name.as_str(), read.root.span.start);
        let path = read.path.iter().rev();
        (read.called, path.fold(root, |at, name| at.property(name)))
    }

    pub(super) fn contains(&self, read: &Read<'_, '_>) -> bool {
        !self.keys.is_empty() && self.keys.contains(&self.key(read))
    }

    /// Whether any fragment binding is a property of the read's root, such as
    /// `settings.filter` when `settings` itself is read. The projection is
    /// file-wide, so this only decides whether a call is run again, never
    /// what the value is.
    pub(super) fn contains_rooted(&self, read: &Read<'_, '_>) -> bool {
        if self.keys.is_empty() || read.called {
            return false;
        }
        let root = self.binding(read.root.name.as_str(), read.root.span.start);
        self.keys.iter().any(|(_, binding)| {
            let mut at = binding;
            while let Binding::Property(inner, _) = at {
                at = inner;
            }
            at == &root && binding != &root
        })
    }

    pub(super) fn collect_imported(&mut self, program: &Program<'_>) {
        for statement in &program.body {
            if let Statement::ImportDeclaration(import) = statement {
                for specifier in import.specifiers.iter().flatten() {
                    let binding = self.declaration(specifier.local().span.start);
                    self.imported.insert(binding);
                }
            }
        }
    }

    /// Whether `expr` is an imported name, or a property of one.
    pub(in crate::embedded) fn is_imported(&self, expr: &Expression<'_>) -> bool {
        Read::of(expr).is_some_and(|read| {
            let root = self.binding(read.root.name.as_str(), read.root.span.start);
            !read.called && self.imported.contains(&root)
        })
    }

    pub(super) fn collect_plain(&mut self, declaration: &VariableDeclaration<'_>) {
        if declaration.kind != VariableDeclarationKind::Const {
            return;
        }
        for declarator in &declaration.declarations {
            if let (BindingPattern::BindingIdentifier(ident), Some(init)) =
                (&declarator.id, &declarator.init)
            {
                if is_plain_literal(init) {
                    self.plain.insert(self.declaration(ident.span.start));
                }
            }
        }
    }

    pub(in crate::embedded::tags) fn is_plain(&self, name: &IdentifierReference<'_>) -> bool {
        self.plain
            .contains(&self.binding(name.name.as_str(), name.span.start))
    }
}
