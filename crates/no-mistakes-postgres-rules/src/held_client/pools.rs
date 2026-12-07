use super::model::{ArgExpr, FileId, ImportKind, PoolId, ProjectProjection};
use super::options::CompiledOptions;
use super::pool_ctor::resolves_to_pool_ctor;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExprResolution {
    Param(usize),
    Pool(PoolId),
    Other,
}

pub(super) struct PoolResolver<'a> {
    project: &'a ProjectProjection,
    direct_pools: FxHashMap<(FileId, &'a str), PoolId>,
    params: FxHashMap<(FileId, usize, &'a str), (u32, usize)>,
    aliases: FxHashMap<(FileId, usize, &'a str), &'a ArgExpr>,
}

impl<'a> PoolResolver<'a> {
    pub(super) fn build(project: &'a ProjectProjection, options: &CompiledOptions) -> Self {
        let mut direct_pools = FxHashMap::default();
        let mut params = FxHashMap::default();
        let mut aliases = FxHashMap::default();

        for (idx, file) in project.files.iter().enumerate() {
            let file_id = FileId(idx as u32);
            for construct in &file.module_constructs {
                if resolves_to_pool_ctor(
                    project,
                    options,
                    file_id,
                    &construct.specifier,
                    &construct.export_path,
                    construct.target_file,
                ) {
                    direct_pools.insert(
                        (file_id, construct.name.as_str()),
                        PoolId {
                            file: file_id,
                            construct_offset: construct.offset,
                        },
                    );
                }
            }
            for param in &file.parameters {
                params.insert(
                    (file_id, param.scope, param.name.as_str()),
                    (param.owner, param.index),
                );
            }
            for alias in &file.local_aliases {
                aliases.insert((file_id, alias.scope, alias.name.as_str()), &alias.target);
            }
        }

        Self {
            project,
            direct_pools,
            params,
            aliases,
        }
    }

    pub(super) fn resolve_expr(
        &self,
        file_id: FileId,
        caller_id: Option<u32>,
        expr: &ArgExpr,
    ) -> ExprResolution {
        let mut visited_locals = FxHashSet::default();
        self.resolve_expr_inner(file_id, caller_id, expr, &mut visited_locals)
    }

    fn resolve_expr_inner(
        &self,
        file_id: FileId,
        caller_id: Option<u32>,
        expr: &ArgExpr,
        visited_locals: &mut FxHashSet<(usize, String)>,
    ) -> ExprResolution {
        match expr {
            ArgExpr::Local { scope, name } => {
                if let Some((owner, index)) = self.params.get(&(file_id, *scope, name.as_str())) {
                    if caller_id == Some(*owner) {
                        return ExprResolution::Param(*index);
                    }
                }
                if *scope == 0 {
                    if let Some(pool_id) =
                        self.resolve_module_binding(file_id, name, &mut FxHashSet::default())
                    {
                        return ExprResolution::Pool(pool_id);
                    }
                }
                if visited_locals.insert((*scope, name.clone())) {
                    if let Some(target) = self.aliases.get(&(file_id, *scope, name.as_str())) {
                        return self.resolve_expr_inner(file_id, caller_id, target, visited_locals);
                    }
                }
                ExprResolution::Other
            }
            ArgExpr::Member(inner, prop) => {
                let ArgExpr::Local { scope: 0, name } = inner.as_ref() else {
                    return ExprResolution::Other;
                };
                let Some(import) = self.project.file(file_id).imports.get(name.as_str()) else {
                    return ExprResolution::Other;
                };
                if import.kind != ImportKind::Namespace {
                    return ExprResolution::Other;
                }
                let Some(target_file) = import.target_file else {
                    return ExprResolution::Other;
                };
                self.resolve_export(target_file, prop, &mut FxHashSet::default())
                    .map_or(ExprResolution::Other, ExprResolution::Pool)
            }
            ArgExpr::Callable(_) | ArgExpr::Unknown => ExprResolution::Other,
        }
    }

    fn resolve_module_binding(
        &self,
        file_id: FileId,
        name: &str,
        visited: &mut FxHashSet<(FileId, String)>,
    ) -> Option<PoolId> {
        if !visited.insert((file_id, name.to_owned())) {
            return None;
        }
        if let Some(&pool_id) = self.direct_pools.get(&(file_id, name)) {
            return Some(pool_id);
        }
        if let Some(import) = self.project.file(file_id).imports.get(name) {
            if import.kind != ImportKind::Namespace {
                let target_file = import.target_file?;
                return self.resolve_export(target_file, &import.imported, visited);
            }
        }
        if let Some(ArgExpr::Local {
            scope: 0,
            name: target,
        }) = self.aliases.get(&(file_id, 0, name))
        {
            return self.resolve_module_binding(file_id, target, visited);
        }
        None
    }

    fn resolve_export(
        &self,
        file_id: FileId,
        export_name: &str,
        visited: &mut FxHashSet<(FileId, String)>,
    ) -> Option<PoolId> {
        let key = (file_id, format!("export:{export_name}"));
        if !visited.insert(key) {
            return None;
        }
        let file = self.project.file(file_id);
        if let Some(export) = file.exports.iter().find(|e| e.exported == export_name) {
            if let Some(reexport_file) = export.reexport_file {
                return self.resolve_export(reexport_file, &export.local, visited);
            }
            return self.resolve_module_binding(file_id, &export.local, visited);
        }
        if export_name == "default" || file.star_reexports.is_empty() {
            return None;
        }
        let mut matched: Option<PoolId> = None;
        for &star_file in &file.star_reexports {
            let mut branch_visited = visited.clone();
            if let Some(pool_id) = self.resolve_export(star_file, export_name, &mut branch_visited)
            {
                if matched.is_some_and(|prev| prev != pool_id) {
                    return None;
                }
                matched = Some(pool_id);
            }
        }
        matched
    }
}
