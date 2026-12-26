//! Lowers every top-level helper to a [`Program`] once per file.

use super::async_silent;
use super::reassigned::ReassignedNames;
use super::shadows::TagShadows;
use super::Resolvable;
use crate::embedded::helpers::program::lower::throwing_names;
use crate::embedded::helpers::program::lower::{lower, Body, Ctx};
use crate::embedded::helpers::program::{CallArg, FrozenEntry, Lists, Program as HelperProgram};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, Program, Statement, VariableDeclaration,
    VariableDeclarationKind,
};
use std::{collections::HashMap, sync::Arc};

type Programs = FxHashMap<String, Arc<HelperProgram>>;

/// Functions that get no program, because they hold no SQL text, and whose
/// bodies are known not to change any SQL.
pub(super) type Silent = FxHashSet<String>;

pub(super) fn lower_all(
    program: &Program<'_>,
    source: &str,
    raw: &HashMap<&str, Resolvable<'_>>,
    shadows: &TagShadows,
    reassigned: &ReassignedNames<'_>,
    builder_types: &std::collections::HashSet<String>,
) -> (Programs, Silent) {
    let rebound = |name: &str| shadows.contains(name);
    let throwing = throwing_names(
        raw.iter()
            .map(|(name, resolvable)| (*name, resolvable.params, resolvable.body)),
    );
    let ctx = Ctx {
        source,
        tags: shadows.imported_tags(),
        builder_types,
        rebound: &rebound,
        throws: &throwing,
    };
    let mut found = (Programs::default(), Silent::default());
    for (name, resolvable) in raw {
        if let Some(lowered) = lower(resolvable.params, Body::Statements(resolvable.body), &ctx) {
            insert(&mut found, name, lowered, throwing.contains(*name));
        }
    }
    for (name, declarator_init) in expression_arrows(program) {
        let Expression::ArrowFunctionExpression(arrow) = unwrap_ts_wrappers(declarator_init) else {
            continue;
        };
        let Some(body) = arrow.body.as_expression() else {
            continue;
        };
        if reassigned.contains(name) || arrow.r#async {
            continue;
        }
        if let Some(lowered) = lower(&arrow.params, Body::Expression(body), &ctx) {
            insert(&mut found, name, lowered, false);
        }
    }
    async_silent::collect(program, &ctx, reassigned, &mut found);
    found
}

pub(super) fn insert(
    (programs, silent): &mut (Programs, Silent),
    name: &str,
    mut lowered: HelperProgram,
    always_throws: bool,
) {
    let known = always_throws || lowered.contributes_sql() || !lowered.scalar_fields.is_empty();
    lowered.join_only = !known && lowered.returns_join();
    if known || lowered.join_only {
        programs.insert(name.to_string(), Arc::new(lowered));
    } else if lowered.keeps_builders() {
        silent.insert(name.to_string());
    } else if lowered.keeps_builders_when_plain() {
        lowered.read_only = true;
        programs.insert(name.to_string(), Arc::new(lowered));
    }
}

/// `const name = (…) => expression` declarations, exported or not.
fn expression_arrows<'a>(program: &'a Program<'a>) -> Vec<(&'a str, &'a Expression<'a>)> {
    let mut found = Vec::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(declaration) => Some(declaration),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => Some(declaration),
                _ => None,
            },
            _ => None,
        };
        if let Some(declaration) = declaration {
            collect_arrows(declaration, &mut found);
        }
    }
    found
}

fn collect_arrows<'a>(
    declaration: &'a VariableDeclaration<'a>,
    found: &mut Vec<(&'a str, &'a Expression<'a>)>,
) {
    if declaration.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &declaration.declarations {
        if let (BindingPattern::BindingIdentifier(ident), Some(init)) =
            (&declarator.id, &declarator.init)
        {
            found.push((ident.name.as_str(), init));
        }
    }
}

impl super::LocalFunctions {
    /// Whether parameter `index` of same-file helper `name` is an `SQLStatement`.
    pub(crate) fn program_takes_builder(&self, name: &str, index: usize) -> bool {
        self.programs
            .get(name)
            .filter(|program| !program.read_only)
            .and_then(|program| program.params.get(index))
            .is_some_and(|param| param.builder)
    }

    pub(crate) fn has_program(&self, name: &str) -> bool {
        self.programs.get(name).is_some_and(|p| !p.read_only)
            || self.guarded_identifiers.contains_key(name)
    }

    pub(crate) fn frozen_object(&self, name: &str) -> Option<(usize, &[FrozenEntry])> {
        let program = self.programs.get(name)?;
        let index = program.frozen_key?;
        (!program.frozen_entries.is_empty()).then_some((index, program.frozen_entries.as_slice()))
    }
}

pub(super) struct SameFile<'a> {
    pub(super) programs: &'a Programs,
    pub(super) silent: &'a Silent,
    pub(super) depth: u8,
}

impl crate::embedded::helpers::program::exec::Callees for SameFile<'_> {
    fn call(
        &mut self,
        name: &str,
        args: &[crate::embedded::helpers::SiteArg],
        strict: bool,
    ) -> crate::embedded::helpers::program::exec::Callee {
        use crate::embedded::helpers::program::exec::{run, Callee, MAX_CALL_DEPTH};
        if self.depth >= MAX_CALL_DEPTH {
            return Callee::Failed;
        }
        let Some(program) = self.programs.get(name).filter(|p| !p.read_only).cloned() else {
            return Callee::without_program(self.silent.contains(name));
        };
        self.depth += 1;
        let outcomes = run(&program, args, None, self, strict);
        self.depth -= 1;
        outcomes.map_or_else(|| program.failure(), Callee::Done)
    }

    fn keeps_builders(&mut self, name: &str, args: &[CallArg]) -> bool {
        self.silent.contains(name)
            || self
                .programs
                .get(name)
                .is_some_and(|program| program.keeps_builders_with(args))
    }
}

impl super::LocalFunctions {
    pub(crate) fn take_silent(&mut self) -> Silent {
        std::mem::take(&mut self.silent)
    }
    pub(crate) fn set_lists(&mut self, lists: Lists) {
        if !lists.is_empty() {
            let lists = Arc::new(lists);
            for program in self.programs.values_mut() {
                Arc::make_mut(program).lists = lists.clone();
            }
        }
    }
    pub(crate) fn take_programs(&mut self) -> Programs {
        let mut programs = std::mem::take(&mut self.programs);
        if !self.joins.is_empty() {
            let joins = Arc::new(std::mem::take(&mut self.joins));
            for program in programs.values_mut() {
                Arc::make_mut(program).joins = joins.clone();
            }
        }
        programs
    }
}
