use no_mistakes_ts_analysis::text::line_number;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Program, Statement,
    TSTypeAliasDeclaration, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

mod bindings;
pub(crate) mod imports;
mod members;
mod property;
mod returned;

#[doc(hidden)]
pub use no_mistakes_rule_kernel::finite_set::{ImportedField, LiteralSet, Target};

#[doc(hidden)]
pub type Targets = BTreeSet<Target>;
#[doc(hidden)]
pub type Sets = BTreeMap<Target, LiteralSet>;

struct Collector<'t, 's> {
    source: &'s str,
    targets: Vec<&'t Target>,
    sets: Sets,
    helpers: returned::Helpers,
    bindings: bindings::ModuleBindings<'s>,
}

/// A module-level declaration wins, exported or not. Only a kind that also
/// reads namespaces and functions falls back to the first one found there.
#[doc(hidden)]
pub fn collect(program: &Program<'_>, targets: &Targets) -> Sets {
    let mut collector = Collector {
        source: program.source_text,
        targets: targets.iter().collect(),
        sets: Sets::new(),
        helpers: returned::Helpers::in_module(program),
        bindings: bindings::ModuleBindings::in_module(program),
    };
    for statement in &program.body {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) =
                    &export.declaration
                {
                    property::interface(&mut collector, interface);
                }
                continue;
            }
            other => other.as_declaration(),
        };
        match declaration {
            Some(Declaration::TSTypeAliasDeclaration(alias)) => {
                property::alias(&mut collector, alias);
                collector.alias(alias);
            }
            Some(Declaration::TSInterfaceDeclaration(interface)) => {
                property::interface(&mut collector, interface);
            }
            Some(Declaration::VariableDeclaration(vars)) => collector.constants(vars),
            _ => {}
        }
    }
    let Collector { targets, sets, .. } = &mut collector;
    targets.retain(|target| !target.module_level_only() && !sets.contains_key(target));
    if !targets.is_empty() {
        // A nested scope can have its own bindings with the name of a module one.
        collector.helpers = returned::Helpers::default();
        collector.bindings = bindings::ModuleBindings::default();
        collector.visit_program(program);
    }
    collector.sets
}

impl Collector<'_, '_> {
    fn alias(&mut self, alias: &TSTypeAliasDeclaration<'_>) {
        let line = line_number(self.source, alias.span.start);
        self.declare(
            alias.id.name.as_str(),
            true,
            line,
            |source, target, _, bindings, set| {
                // A type parameter can shadow a module alias of the same name.
                if alias.type_parameters.is_some() {
                    set.unsupported.insert(line);
                    return;
                }
                bindings::from_type(source, target, bindings, &alias.type_annotation, set);
            },
        );
    }

    fn constants(&mut self, vars: &VariableDeclaration<'_>) {
        if !vars.kind.is_const() {
            return;
        }
        for var in &vars.declarations {
            let BindingPattern::BindingIdentifier(id) = &var.id else {
                continue;
            };
            let line = line_number(self.source, id.span.start);
            self.declare(
                id.name.as_str(),
                false,
                line,
                |source, target, helpers, bindings, set| {
                    members::from_initializer(
                        source,
                        target,
                        helpers,
                        bindings,
                        var.init.as_ref(),
                        set,
                    );
                },
            );
        }
    }

    fn declare(
        &mut self,
        name: &str,
        is_type: bool,
        line: usize,
        read: impl Fn(&str, &Target, &returned::Helpers, &bindings::ModuleBindings<'_>, &mut LiteralSet),
    ) {
        for target in &self.targets {
            if matches!(target, Target::TypeProperty { .. })
                || target.name() != name
                || target.is_type() != is_type
                || self.sets.contains_key(target)
            {
                continue;
            }
            let mut set = LiteralSet {
                line,
                ..Default::default()
            };
            read(self.source, target, &self.helpers, &self.bindings, &mut set);
            self.sets.insert((*target).clone(), set);
        }
    }
}

impl<'a> Visit<'a> for Collector<'_, '_> {
    fn visit_ts_type_alias_declaration(&mut self, alias: &TSTypeAliasDeclaration<'a>) {
        self.alias(alias);
    }

    fn visit_variable_declaration(&mut self, vars: &VariableDeclaration<'a>) {
        self.constants(vars);
        walk::walk_variable_declaration(self, vars);
    }
}

pub(super) fn for_file(
    context: &super::TsFactContext,
    path: &std::path::Path,
    program: &Program<'_>,
) -> Option<std::sync::Arc<Sets>> {
    let targets = context.literal_targets.get(path)?;
    let mut sets = collect(program, targets);
    for field in sets.values_mut().flat_map(|set| &mut set.exclusions) {
        field.module =
            crate::codebase::ts_resolver::normalize_path(&path.with_file_name(&field.module));
    }
    Some(std::sync::Arc::new(sets))
}
