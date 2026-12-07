use super::model::{ArgExpr, FileId, ImportKind, PoolId, ProjectProjection};
use super::options::CompiledOptions;
use super::pool_ctor::resolves_to_pool_ctor;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExprResolution {
    Param(usize),
    Pool(PoolId),
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExportResolution {
    Found(PoolId),
    Ambiguous,
    Missing,
}

pub(super) struct PoolResolver<'a> {
    pub(super) project: &'a ProjectProjection,
    pub(super) direct_pools: FxHashMap<(FileId, &'a str), PoolId>,
    params: FxHashMap<(FileId, usize, &'a str), (u32, usize)>,
    pub(super) aliases: FxHashMap<(FileId, usize, &'a str), &'a ArgExpr>,
    pub(super) export_cache: RefCell<FxHashMap<(FileId, String), ExportResolution>>,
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
            export_cache: RefCell::new(FxHashMap::default()),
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
                    let (res, _) =
                        self.resolve_module_binding(file_id, name, &mut FxHashSet::default());
                    if let ExportResolution::Found(pool_id) = res {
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
            ArgExpr::Member(inner, prop) => self.resolve_member_expr(file_id, inner, prop),
            ArgExpr::Callable(_) | ArgExpr::Unknown => ExprResolution::Other,
        }
    }

    fn resolve_member_expr(&self, file_id: FileId, inner: &ArgExpr, prop: &str) -> ExprResolution {
        let ArgExpr::Local { scope: 0, name } = inner else {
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
        match self
            .resolve_export(target_file, prop, &mut FxHashSet::default())
            .0
        {
            ExportResolution::Found(pool_id) => ExprResolution::Pool(pool_id),
            ExportResolution::Ambiguous | ExportResolution::Missing => ExprResolution::Other,
        }
    }
}
