use super::import_cache::{CacheKey, ImportCache};
use super::imported_exports::{find_export, resolve_local_export, Exported};
use super::imported_resolve::{imported_callee, resolve_relative_module, ImportContext};
use super::returns::{analyze_returns, ReturnOutcome};
use super::Writes;
use no_mistakes_ts_analysis::source_access::{read_prepared_or_open, SourceAccess};
use oxc_ast::ast::{BindingPattern, Expression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::SemanticBuilder;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const MAX_IMPORT_DEPTH: usize = 4;

struct ImportCheck<'a> {
    sources: Option<&'a dyn SourceAccess>,
    cache: ImportCache,
    arg: Option<(usize, bool)>,
    name_only: bool,
    depth: usize,
    seen: BTreeSet<(PathBuf, String)>,
}

#[derive(Clone)]
pub(super) struct ImportedSummary {
    arg_readonly: bool,
    returns: ReturnOutcome,
}

impl Writes<'_, '_> {
    pub(super) fn readonly_imported_arg(
        &self,
        callee: &Expression<'_>,
        arg_index: usize,
        top_level_config: bool,
    ) -> bool {
        self.inspect_imported(callee, Some((arg_index, top_level_config)))
            .is_some_and(|summary| summary.arg_readonly)
    }

    pub(super) fn imported_returns(&self, callee: &Expression<'_>) -> Option<ReturnOutcome> {
        self.inspect_imported(callee, None)
            .map(|summary| summary.returns)
    }

    fn inspect_imported(
        &self,
        callee: &Expression<'_>,
        arg: Option<(usize, bool)>,
    ) -> Option<ImportedSummary> {
        let ctx = self.imports?;
        if self.depth >= MAX_IMPORT_DEPTH {
            return None;
        }
        let (specifier, export_name) = imported_callee(self, callee)?;
        let key: CacheKey = (
            ctx.path.to_path_buf(),
            specifier.clone(),
            export_name.clone(),
            arg,
            self.name_only,
            self.depth,
        );
        if let Some(hit) = self.import_cache.get(&key) {
            return hit;
        }
        let mut check = ImportCheck {
            sources: ctx.sources,
            cache: self.import_cache.clone(),
            arg,
            name_only: self.name_only,
            depth: self.depth + 1,
            seen: BTreeSet::new(),
        };
        let summary = check.inspect(ctx.path, &specifier, &export_name);
        self.import_cache.insert(key, summary.clone());
        summary
    }
}

impl ImportCheck<'_> {
    fn inspect(
        &mut self,
        from: &Path,
        specifier: &str,
        export_name: &str,
    ) -> Option<ImportedSummary> {
        if self.depth > MAX_IMPORT_DEPTH {
            return None;
        }
        let target_path = resolve_relative_module(from, specifier, self.sources)?;
        if !self
            .seen
            .insert((target_path.clone(), export_name.to_string()))
        {
            return None;
        }
        // Without a summary, the callee counts as one that can change the config.
        // ast-grep-ignore: no-discarded-source-read
        let source = read_prepared_or_open(self.sources, &target_path).ok()?;
        crate::ast::with_program(&target_path, &source, |program, _| {
            self.inspect_program(program, &target_path, export_name)
        })
        .ok()
        .flatten()
    }

    fn inspect_program(
        &mut self,
        program: &Program<'_>,
        path: &Path,
        export_name: &str,
    ) -> Option<ImportedSummary> {
        let mut exported = find_export(program, export_name)?;
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        let mut seen_locals = BTreeSet::new();
        let func = loop {
            match exported {
                Exported::Reexport(spec, orig) => {
                    self.depth += 1;
                    let result = self.inspect(path, &spec, &orig);
                    self.depth -= 1;
                    return result;
                }
                Exported::Function(func) => break func,
                Exported::Local(local) => {
                    if !seen_locals.insert(local) || seen_locals.len() > MAX_IMPORT_DEPTH {
                        return None;
                    }
                    exported = resolve_local_export(&semantic, local)?;
                }
            }
        };
        let (param_pattern, strict_all) = match self.arg {
            Some((arg_index, top_level_config)) => {
                let param = func.params.items.get(arg_index)?;
                let pattern = unwrap_assignment_pattern(&param.pattern);
                let strict =
                    !top_level_config || !matches!(pattern, BindingPattern::BindingIdentifier(_));
                (Some(pattern), strict)
            }
            None => (None, false),
        };
        let mut writes = Writes {
            semantic: &semantic,
            invalid: BTreeMap::new(),
            name_only: self.name_only && !strict_all,
            strict_all,
            next_mount: false,
            pending: Vec::new(),
            aliases: BTreeMap::new(),
            maps: Default::default(),
            imports: Some(ImportContext {
                path,
                sources: self.sources,
            }),
            depth: self.depth,
            import_cache: self.cache.clone(),
            confined_span: Some(func.span),
            active_returns: RefCell::new(BTreeSet::new()),
            generator_reads: Vec::new(),
        };
        writes.visit_program(program);
        let returns = analyze_returns(&writes, func);
        let arg_readonly = match param_pattern {
            Some(pattern) if !writes.uses_unbound_arguments(func.span) => {
                writes.invalidate(None);
                writes.check_generator_reads(None);
                pattern.get_binding_identifiers().iter().all(|id| {
                    id.symbol_id
                        .get()
                        .is_some_and(|symbol| !writes.invalid.contains_key(&symbol))
                })
            }
            _ => false,
        };
        Some(ImportedSummary {
            arg_readonly,
            returns,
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
