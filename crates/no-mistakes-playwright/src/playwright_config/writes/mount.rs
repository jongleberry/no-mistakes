use super::{filter_bindings, BTreeMap, Expression, Program, Writes};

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
    let mut result = MountWrites::default();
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
#[derive(Clone, Default)]
pub struct MountWrites {
    origins: origins::Origins,
    opaque: std::collections::BTreeSet<String>,
    paths: BTreeMap<String, Vec<Vec<Option<String>>>>,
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
                if !matches!(var.id, BindingPattern::BindingIdentifier(_)) {
                    for id in var.id.get_binding_identifiers() {
                        if !bindings.contains_key(id.name.as_str())
                            || id
                                .symbol_id
                                .get()
                                .is_some_and(|symbol| self.origins.changed(symbol))
                        {
                            self.opaque.insert(id.name.to_string());
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.opaque.contains(name)
    }

    pub(crate) fn overlaps(&self, name: &str, keys: &[Option<String>]) -> bool {
        self.paths.get(name).is_some_and(|paths| {
            paths.iter().any(|path| {
                let selected = keys
                    .iter()
                    .rev()
                    .map(Option::as_deref)
                    .chain([Some("basePath")]);
                path.iter().zip(selected).all(|(written, selected)| {
                    written.is_none() || selected.is_none() || written.as_deref() == selected
                })
            })
        })
    }
}

impl Writes<'_, '_> {
    // Share the bounded alias traversal with runner writes. Only a direct
    // basePath write invalidates the root before selection.
    pub(super) fn relevant(&mut self, target: &super::Target, cause: super::Mutation) -> bool {
        let Some(result) = self.next_mount.as_deref_mut() else {
            return true;
        };
        if cause == super::Mutation::Write {
            result.origins.record(target);
        }
        let scope = self.semantic.scoping();
        if cause == super::Mutation::Write
            && scope.symbol_scope_id(target.symbol) == scope.root_scope_id()
            && !target.path.is_empty()
        {
            result
                .paths
                .entry(scope.symbol_name(target.symbol).to_owned())
                .or_default()
                .push(target.path.clone());
        }
        !matches!(target.path.first(), Some(Some(key)) if key != "basePath")
    }
}
