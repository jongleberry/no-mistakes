use super::{effects, selecting, Ctx};
use crate::integration_tests::test_config::shared_project_arrays::ExprMap;
use crate::integration_tests::test_config::vitest::ListSource;
use oxc_ast::ast::{ObjectExpression, Program};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// Names whose value the caller or the callback body decides at runtime.
#[derive(Clone, Default)]
pub(in super::super) struct Unstable {
    pub(super) names: BTreeSet<String>,
    pub(super) writes: Vec<(effects::imported::Write, BTreeSet<String>)>,
    /// The ones that a statement changes, so a value that was read is out of date.
    pub(super) changed: BTreeSet<String>,
    /// The ones that can hold a field that selects tests, although their first value
    /// has none: `const base = {}; base.include = ['...']`.
    pub(super) spreads: BTreeSet<String>,
}

impl Unstable {
    // A merge can read the same list in several objects. Only discharge a write
    // for the object that consumed it. Projects have independent lists even
    // when the root also reads the exact same literal.
    pub(in super::super) fn apply(
        &self,
        object: &ObjectExpression<'_>,
        ctx: &Ctx<'_, '_>,
        options: &mut crate::integration_tests::test_config::vitest::Options,
        projects: bool,
    ) -> Cow<'_, Self> {
        let mut local = Cow::Borrowed(self);
        let mut replaced = false;
        for (write, names) in &self.writes {
            if !write.apply(object, ctx, options, &mut replaced) || projects {
                local.to_mut().mark_changed(names);
            }
        }
        local
    }

    fn mark_changed(&mut self, names: &BTreeSet<String>) {
        self.names.extend(names.iter().cloned());
        self.changed.extend(names.iter().cloned());
        self.spreads.extend(names.iter().cloned());
    }

    pub(in super::super) fn for_config(program: &Program<'_>, ctx: &Ctx<'_, '_>) -> Self {
        effects::changed_by_module(program, ctx)
    }

    /// Standalone list and workspace readers have no config object to replay writes on.
    pub(in super::super) fn of_module(program: &Program<'_>, ctx: &Ctx<'_, '_>) -> Self {
        let mut unstable = Self::for_config(program, ctx);
        for (_, names) in std::mem::take(&mut unstable.writes) {
            unstable.mark_changed(&names);
        }
        unstable
    }

    /// The first value of a changed name proves nothing about the later one. The name
    /// counts as assigned again, which tells it from a name that is declared nowhere.
    pub(in super::super) fn forget(&self, ctx: &mut Ctx<'_, '_>) {
        for name in &self.names {
            let declared = ctx.bindings.remove(name).is_some();
            if declared && !ctx.functions.contains_key(name) {
                ctx.reassigned.insert(name.clone());
            }
        }
    }

    pub(in super::super) fn changed_imports(&self, ctx: &Ctx<'_, '_>) -> Vec<String> {
        self.changed
            .iter()
            .filter(|name| ctx.imports.contains_key(*name))
            .cloned()
            .collect()
    }

    pub(in super::super) fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    /// Whether a statement changes a list after its value was read, or can add one.
    pub(in super::super) fn outdates(&self, source: &ListSource) -> bool {
        let written = if source.bare {
            &self.spreads
        } else {
            &self.changed
        };
        !source.names.is_disjoint(written)
    }

    /// Whether a field that selects tests reads one of these names.
    pub(in super::super) fn changes(
        &self,
        object: &ObjectExpression<'_>,
        ctx: &Ctx<'_, '_>,
    ) -> bool {
        if self.names.is_empty() {
            return false;
        }
        let (names, spreads) = selecting::selecting_names(object, ctx);
        !self.names.is_disjoint(&names) || !self.spreads.is_disjoint(&spreads)
    }

    /// The names that a function body does not declare again.
    pub(super) fn without(&self, locals: &ExprMap<'_>) -> Self {
        let mut outer = self.clone();
        for names in [&mut outer.names, &mut outer.changed, &mut outer.spreads] {
            names.retain(|name| !locals.contains_key(name));
        }
        outer
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.names.extend(other.names);
        self.writes.extend(other.writes);
        self.changed.extend(other.changed);
        self.spreads.extend(other.spreads);
    }
}

/// The names that the statements of a module change.
pub(in super::super::super) fn changed_names(
    program: &Program<'_>,
    ctx: &Ctx<'_, '_>,
) -> BTreeSet<String> {
    Unstable::of_module(program, ctx).changed
}
