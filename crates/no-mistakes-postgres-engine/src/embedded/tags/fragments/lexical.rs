use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, IdentifierReference, ObjectExpression, ObjectPropertyKind, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
mod calls;
mod evidence;
mod inputs;
mod plain;
mod writes;
pub(in crate::embedded) use writes::Source;
mod projections;
mod properties;
#[path = "lexical/read.rs"]
mod read;
mod results;
mod setters;
pub(in crate::embedded) use read::Read;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Binding {
    Local(u32),
    Literal(u32),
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

pub(super) enum Field {
    Named(String, bool), // name and whether the initializer is proven plain
    Spread(Option<Key>),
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

/// Null, like a numeric, text or boolean initializer, cannot hold a SQL fragment.
pub(super) fn plain_initializer(init: &Expression<'_>) -> bool {
    is_plain_literal(init) || matches!(unwrap_ts_wrappers(init), Expression::NullLiteral(_))
}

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
    pub(super) shared: super::shared::Shared,
    pub(super) offsets: FxHashMap<u32, u32>,
    pub(super) aliases: FxHashMap<Key, Vec<Key>>,
    pub(super) objects: FxHashMap<Key, Vec<Field>>,
    pub(super) inputs: inputs::Inputs,
    pub(super) related: FxHashSet<Binding>,
    pub(super) written_related: FxHashSet<Binding>,
    pub(super) non_plain_subtrees: results::WritePaths,
    pub(super) calls: calls::Calls,
    pub(super) opaque: FxHashSet<Key>,
    pub(super) sources: FxHashMap<Binding, Source>,
    pub(super) parameter_writes: FxHashMap<Binding, Vec<(String, Source)>>,
    pub(super) written: FxHashMap<Key, FxHashMap<String, evidence::FieldWrites>>,
    pub(super) awaited: FxHashMap<(u32, u32), u32>,
    pub(super) keys: FxHashSet<Key>,
    pub(super) plain_writes: FxHashSet<Binding>,
    pub(super) template_helpers: FxHashSet<u32>,
    pub(super) scalar_helpers: FxHashSet<u32>,
    pub(super) arrays: FxHashSet<u32>,
    pub(super) defaults: FxHashMap<Binding, Source>,
    pub(super) field_imports: FxHashMap<Binding, String>,
    pub(super) imported_fields: FxHashMap<Binding, Vec<(String, String, u32)>>,
    pub(super) plain: FxHashSet<Binding>,
    /// A parameter in a returned expression needs the caller's actual argument.
    pub(super) parameters: FxHashSet<Binding>,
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
        self.selected(self.key(read), false)
    }

    /// A whole object may carry a fragment through any descendant. A property
    /// read carries only its own subtree, never a sibling's fragment.
    pub(super) fn contains_rooted(&self, read: &Read<'_, '_>) -> bool {
        !read.called && self.selected(self.key(read), true)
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
            if let Some(init) = &declarator.init {
                self.note_constant(&declarator.id, init);
            }
        }
    }

    pub(in crate::embedded::tags) fn is_plain(&self, name: &IdentifierReference<'_>) -> bool {
        self.plain
            .contains(&self.binding(name.name.as_str(), name.span.start))
    }
}

impl super::SqlTagNames {
    // Read paths run leaf first. Project the receiver before comparing it
    // with the argument, so outer.inner.lock selects inner, not outer.
    pub(in crate::embedded) fn object_id(
        &self,
        at: u32,
        path: &[std::borrow::Cow<'_, str>],
    ) -> Option<u32> {
        let mut key = (false, Binding::Local(*self.fragments.offsets.get(&at)?));
        for name in path.iter().rev() {
            key = self.fragments.receiver_field(&key, name)?;
        }
        match self.fragments.receiver(key)?.1 {
            Binding::Local(id) | Binding::Literal(id) => Some(id),
            _ => None,
        }
    }
}
