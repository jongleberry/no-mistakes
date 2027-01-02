use super::{filter_bindings, BTreeMap, Expression, Mutation, Program, Writes};
use oxc_ast::ast::CallExpression;

mod initializers;
mod origins;

pub(crate) enum Selection<'a> {
    Profile(&'a str),
    Mount(&'a mut MountWrites),
}

/// Imports and invalidated bindings are opaque when they supply the config.
/// Wrapper callees are separate from their config arguments.
pub fn exclude_config_writes<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> MountWrites {
    exclude_config_writes_for_keys(program, bindings, &["basePath"])
}

pub fn exclude_config_writes_for_keys<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    tracked_keys: &'static [&'static str],
) -> MountWrites {
    let mut result = MountWrites {
        tracked_keys,
        ..Default::default()
    };
    let mut opaque: std::collections::BTreeSet<_> = filter_bindings(
        program,
        bindings,
        false,
        Some(Selection::Mount(&mut result)),
        None,
        |_, written| written,
    )
    .invalidated
    .into_keys()
    .collect();
    for statement in &program.body {
        if let oxc_ast::ast::Statement::ImportDeclaration(import) = statement {
            opaque.extend(
                import
                    .specifiers
                    .iter()
                    .flatten()
                    .map(|spec| spec.local().name.to_string()),
            );
        }
    }
    result.opaque = opaque;
    result.unknown_patterns(&program.body, bindings);
    result
}

pub(super) fn split(selection: Option<Selection<'_>>) -> (Option<&str>, Option<&mut MountWrites>) {
    match selection {
        Some(Selection::Profile(name)) => (Some(name), None),
        Some(Selection::Mount(result)) => (None, Some(result)),
        None => (None, None),
    }
}

/// Delay path filtering until the config reader knows what a wrapper or
/// factory actually returns. Member lookup collects keys from leaf to root.
#[derive(Clone)]
pub struct MountWrites {
    origins: origins::Origins,
    initializers: initializers::Index,
    opaque: std::collections::BTreeSet<String>,
    symbols: BTreeMap<String, super::SymbolId>,
    tracked_keys: &'static [&'static str],
    // Reference offset to declaration offset for names bound below module scope.
    pub(crate) local_declarations: BTreeMap<u32, u32>,
}

impl Default for MountWrites {
    fn default() -> Self {
        Self {
            origins: Default::default(),
            initializers: Default::default(),
            opaque: Default::default(),
            symbols: Default::default(),
            tracked_keys: &["basePath"],
            local_declarations: Default::default(),
        }
    }
}

impl MountWrites {
    pub(crate) fn unknown_patterns(
        &mut self,
        statements: &[oxc_ast::ast::Statement<'_>],
        bindings: &BTreeMap<String, &Expression<'_>>,
    ) {
        use oxc_ast::ast::{BindingPattern, Declaration, Statement};
        for statement in statements {
            let vars = match statement {
                Statement::VariableDeclaration(vars) => vars,
                Statement::ExportDeclaration(export) => {
                    let Declaration::VariableDeclaration(vars) = &export.declaration else {
                        continue;
                    };
                    vars
                }
                _ => continue,
            };
            for var in &vars.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&var.id, &var.init) {
                    if let Some(symbol) = id.symbol_id.get() {
                        self.index_initializer(symbol, init);
                    }
                }
                for id in var.id.get_binding_identifiers() {
                    let Some(symbol) = id.symbol_id.get() else {
                        continue;
                    };
                    let name = id.name.to_string();
                    if self.symbols.insert(name.clone(), symbol).is_some() {
                        self.opaque.remove(&name);
                    }
                    if !matches!(var.id, BindingPattern::BindingIdentifier(_))
                        && (!bindings.contains_key(&name)
                            || self.origins.changed(symbol, &[], self.tracked_keys))
                    {
                        self.opaque.insert(name);
                    }
                }
            }
        }
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.opaque.contains(name)
    }

    pub(crate) fn tracked_keys(&self) -> &'static [&'static str] {
        self.tracked_keys
    }

    pub(crate) fn has_any_write(&self, name: &str) -> bool {
        let s = self.symbols.get(name);
        self.opaque.contains(name) || s.is_some_and(|sym| self.origins.has_writes_for(*sym))
    }

    pub(crate) fn overlaps(&self, name: &str, keys: &[Option<String>]) -> bool {
        self.symbols
            .get(name)
            .is_some_and(|symbol| self.origins.changed(*symbol, keys, self.tracked_keys))
    }
}

impl Writes<'_, '_> {
    // Share the bounded alias traversal with runner writes. Only a direct
    // write to a tracked root key invalidates the root before selection.
    pub(super) fn relevant(&mut self, target: &super::Target, cause: super::Mutation) -> bool {
        let Some(result) = self.next_mount.as_deref_mut() else {
            return true;
        };
        if cause == super::Mutation::Write {
            result.origins.record(target);
        }
        !matches!(
            target.path.first(),
            Some(Some(key)) if !result.tracked_keys.contains(&key.as_str())
        )
    }

    // Array mutations can change both the order and arity of spread arguments.
    pub(super) fn array_mutation(&mut self, call: &CallExpression<'_>) {
        const MUTATORS: &[&str] = &[
            "push",
            "pop",
            "shift",
            "unshift",
            "splice",
            "reverse",
            "sort",
            "copyWithin",
            "fill",
        ];
        let Some(method) = call.callee.get_inner_expression().as_member_expression() else {
            return;
        };
        if method
            .static_property_name()
            .and_then(|key| key.as_str())
            .is_some_and(|name| MUTATORS.contains(&name))
        {
            for target in self.roots(method.object()) {
                if let Some(slot) = target.apply(&[None], Mutation::Write) {
                    self.pending.push((slot, Mutation::Write));
                }
            }
        }
    }
}
