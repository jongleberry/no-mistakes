use super::{mutations::expr_root, ObjectBinding};
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarationKind, VariableDeclarator};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{OnceCell, RefCell};

type BindingsByName<'a> = FxHashMap<&'a str, Vec<ObjectBinding<'a>>>;

struct Writes {
    mutated: FxHashSet<u32>,
    replaced: FxHashSet<u32>,
}

#[derive(Default)]
pub struct ObjectBindings<'a> {
    by_name: OnceCell<BindingsByName<'a>>,
    declarations: RefCell<Vec<ObjectBinding<'a>>>,
    mutable_initializers: FxHashMap<u32, &'a Expression<'a>>,
    mutated_roots: RefCell<Vec<(&'a str, u32)>>,
    reassignments: RefCell<Vec<(&'a str, u32, bool)>>,
    writes: OnceCell<Writes>,
}

impl<'a> ObjectBindings<'a> {
    pub fn lookup(&self, name: &str, at: u32) -> Option<&ObjectBinding<'a>> {
        let binding = ObjectBinding::in_scope(self.named(name), name, at)?;
        (at >= binding.visible_from).then_some(binding)
    }

    pub fn is_mutated(&self, resolve_at: u32) -> bool {
        self.writes().mutated.contains(&resolve_at)
    }

    /// Clearing a handle at shutdown cannot redirect a send to another queue.
    pub fn is_replaced(&self, resolve_at: u32) -> bool {
        self.writes().replaced.contains(&resolve_at)
    }

    fn writes(&self) -> &Writes {
        self.writes.get_or_init(|| {
            let mut mutated = FxHashSet::default();
            for (name, at) in self.mutated_roots.take() {
                let mut current = self.mutation_binding(name, at);
                while let Some(binding) = current {
                    // Each binding has at most one alias target, so a repeated
                    // binding ends the walk even for cycles or shared tails.
                    if !mutated.insert(binding.resolve_at) {
                        break;
                    }
                    current = binding
                        .init
                        .or_else(|| self.possible_object(binding.resolve_at))
                        .and_then(expr_root)
                        .and_then(|(name, at)| self.mutation_binding(name, at));
                }
            }
            // Rebinding changes only the variable. Process it last so it cannot
            // stop a separate member write from reaching the aliased object.
            let mut replaced = FxHashSet::default();
            for (name, at, clear) in self.reassignments.take() {
                if let Some(binding) = self.mutation_binding(name, at) {
                    mutated.insert(binding.resolve_at);
                    if !clear {
                        replaced.insert(binding.resolve_at);
                    }
                }
            }
            Writes { mutated, replaced }
        })
    }

    fn mutation_binding(&self, name: &str, at: u32) -> Option<&ObjectBinding<'a>> {
        let binding = self.lookup(name, at)?;
        // Namespace masks hide sibling values, but writes still reach the export.
        match binding.exported_at {
            Some(origin) => self.lookup(name, origin),
            None => Some(binding),
        }
    }

    /// An imported call usually has no local declaration. Check a short
    /// declaration list directly, bounding the scan for call-heavy modules.
    pub fn shadows_import(&self, name: &str, at: u32) -> bool {
        if !self.is_indexed() && self.declarations.borrow().len() <= 16 {
            return ObjectBinding::in_scope(&self.declarations.borrow(), name, at).is_some();
        }
        ObjectBinding::in_scope(self.named(name), name, at).is_some()
    }

    pub fn named(&self, name: &str) -> &[ObjectBinding<'a>] {
        self.by_name
            .get_or_init(|| {
                let mut by_name = BindingsByName::default();
                for binding in self.declarations.take() {
                    by_name.entry(binding.name).or_default().push(binding);
                }
                by_name
            })
            .get(name)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    // Non-const declarations never set ObjectBinding::init. String lookup
    // can use a separately stored initializer while the binding stays unchanged.
    pub(super) fn object_initializer(
        &mut self,
        kind: VariableDeclarationKind,
        decl: &'a VariableDeclarator<'a>,
    ) -> Option<&'a Expression<'a>> {
        if kind == VariableDeclarationKind::Const {
            return decl
                .init
                .as_ref()
                .map(no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers);
        }
        if let (BindingPattern::BindingIdentifier(_), Some(init)) = (&decl.id, &decl.init) {
            let value = init.get_inner_expression();
            if matches!(
                value,
                Expression::ObjectExpression(_)
                    | Expression::Identifier(_)
                    | Expression::StringLiteral(_)
                    | Expression::TemplateLiteral(_)
            ) {
                self.mutable_initializers
                    .insert(decl.span.end.saturating_sub(1), value);
            }
        }
        None
    }

    pub fn stable_binding(&self, name: &str, at: u32) -> Option<&ObjectBinding<'a>> {
        self.lookup(name, at)
            .filter(|binding| !self.is_mutated(binding.resolve_at))
    }

    pub fn possible_object(&self, resolve_at: u32) -> Option<&'a Expression<'a>> {
        self.mutable_initializers
            .get(&resolve_at)
            .copied()
            .filter(|expr| {
                matches!(
                    expr,
                    Expression::ObjectExpression(_) | Expression::Identifier(_)
                )
            })
    }

    /// A lexical string lookup may follow an unchanged let or var too.
    pub fn stable_initializer(&self, binding: &ObjectBinding<'a>) -> Option<&'a Expression<'a>> {
        if self.is_mutated(binding.resolve_at) {
            return None;
        }
        binding
            .init
            .or_else(|| self.mutable_initializers.get(&binding.resolve_at).copied())
    }

    pub fn is_indexed(&self) -> bool {
        self.by_name.get().is_some()
    }

    pub(super) fn insert(&mut self, binding: ObjectBinding<'a>) {
        self.declarations.get_mut().push(binding);
    }

    pub(super) fn record_reassignment(&mut self, name: &'a str, at: u32, clear: bool) {
        self.reassignments.get_mut().push((name, at, clear));
    }

    pub(super) fn record_mutated_root(&mut self, name: &'a str, at: u32) {
        self.mutated_roots.get_mut().push((name, at));
    }
}
