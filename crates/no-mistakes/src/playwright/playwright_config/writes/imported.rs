use super::imported_exports::{find_export, resolve_local_export, Exported};
use super::imported_resolve::{imported_callee, resolve_relative_module, ImportContext};
use super::Writes;
use crate::codebase::ts_source::SourceStore;
use oxc_ast::ast::{BindingPattern, Expression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::SemanticBuilder;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_IMPORT_DEPTH: usize = 4;

struct ImportCheck<'a> {
    sources: Option<&'a SourceStore>,
    arg_index: usize,
    top_level_config: bool,
    name_only: bool,
    depth: usize,
    seen: BTreeSet<(PathBuf, String)>,
}

impl Writes<'_, '_> {
    pub(super) fn readonly_imported_arg(
        &self,
        callee: &Expression<'_>,
        arg_index: usize,
        top_level_config: bool,
    ) -> bool {
        let Some(ctx) = self.imports else {
            return false;
        };
        if self.depth >= MAX_IMPORT_DEPTH {
            return false;
        }
        let Some((specifier, export_name)) = imported_callee(self, callee) else {
            return false;
        };
        let mut check = ImportCheck {
            sources: ctx.sources,
            arg_index,
            top_level_config,
            name_only: self.name_only,
            depth: self.depth + 1,
            seen: BTreeSet::new(),
        };
        check.inspect(ctx.path, &specifier, &export_name)
    }
}

impl ImportCheck<'_> {
    fn inspect(&mut self, from: &Path, specifier: &str, export_name: &str) -> bool {
        if self.depth > MAX_IMPORT_DEPTH {
            return false;
        }
        let Some(target_path) = resolve_relative_module(from, specifier, self.sources) else {
            return false;
        };
        if !self
            .seen
            .insert((target_path.clone(), export_name.to_string()))
        {
            return false;
        }
        let Ok(source) = SourceStore::read_prepared_or_open(self.sources, &target_path) else {
            return false;
        };
        crate::playwright::ast::with_program(&target_path, &source, |program, _| {
            self.inspect_program(program, &target_path, export_name)
        })
        .unwrap_or(false)
    }

    fn inspect_program(&mut self, program: &Program<'_>, path: &Path, export_name: &str) -> bool {
        let Some(exported) = find_export(program, export_name) else {
            return false;
        };
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        let (params, func_span) = match exported {
            Exported::Reexport(spec, orig) => {
                self.depth += 1;
                let ok = self.inspect(path, &spec, &orig);
                self.depth -= 1;
                return ok;
            }
            Exported::Function(params, span) => (params, span),
            Exported::Local(local) => match resolve_local_export(&semantic, local) {
                Some(Exported::Function(params, span)) => (params, span),
                Some(Exported::Reexport(spec, orig)) => {
                    self.depth += 1;
                    let ok = self.inspect(path, &spec, &orig);
                    self.depth -= 1;
                    return ok;
                }
                _ => return false,
            },
        };
        let Some(param) = params.items.get(self.arg_index) else {
            return false;
        };
        let pattern = unwrap_assignment_pattern(&param.pattern);
        let strict_all =
            !self.top_level_config || !matches!(pattern, BindingPattern::BindingIdentifier(_));
        let mut writes = Writes {
            semantic: &semantic,
            invalid: BTreeMap::new(),
            name_only: self.name_only && !strict_all,
            strict_all,
            pending: Vec::new(),
            aliases: BTreeMap::new(),
            maps: Default::default(),
            imports: Some(ImportContext {
                path,
                sources: self.sources,
            }),
            depth: self.depth,
            confined_span: Some(func_span),
        };
        writes.visit_program(program);
        if writes.uses_unbound_arguments(func_span) {
            return false;
        }
        writes.invalidate(None);
        pattern.get_binding_identifiers().iter().all(|id| {
            id.symbol_id
                .get()
                .is_some_and(|symbol| !writes.invalid.contains_key(&symbol))
        })
    }
}

pub(super) fn unwrap_assignment_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
) -> &'a BindingPattern<'a> {
    match pattern {
        BindingPattern::AssignmentPattern(assign) => unwrap_assignment_pattern(&assign.left),
        other => other,
    }
}
