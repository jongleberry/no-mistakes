use super::field_pools::FieldPools;
use super::mappers::mapper_callback;
use super::model::{ArgExpr, CallSite, CallableKey, FileId, ImportKind, PoolId, ProjectProjection};
use super::options::CompiledOptions;
use super::pool_ctor::resolves_to_pool_ctor;
use super::typed_pools::TypedPools;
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
    pub(super) options: &'a CompiledOptions,
    pub(super) direct_pools: FxHashMap<(FileId, usize, &'a str), PoolId>,
    pub(super) calls_by_offset: FxHashMap<(FileId, u32), &'a CallSite>,
    /// Every mapper of the chain at an offset: `.map(f)` in `ids.map(f).filter(Boolean)`.
    pub(super) mappers_by_offset: FxHashMap<(FileId, u32), Vec<&'a CallSite>>,
    params: FxHashMap<(FileId, usize, &'a str), (u32, usize)>,
    pub(super) typed: TypedPools<'a>,
    pub(super) fields: FieldPools<'a>,
    pub(super) aliases: FxHashMap<(FileId, usize, &'a str), &'a ArgExpr>,
    pub(super) export_cache: RefCell<FxHashMap<(FileId, String), ExportResolution>>,
    pub(super) active_factories: RefCell<FxHashSet<CallableKey>>,
}

impl<'a> PoolResolver<'a> {
    pub(super) fn build(project: &'a ProjectProjection, options: &'a CompiledOptions) -> Self {
        let mut direct_pools = FxHashMap::default();
        let mut calls_by_offset = FxHashMap::default();
        let mut mappers_by_offset = FxHashMap::<_, Vec<_>>::default();
        let mut params = FxHashMap::default();
        let mut aliases = FxHashMap::default();

        for (idx, file) in project.files.iter().enumerate() {
            let file_id = FileId(idx as u32);
            for bc in &file.binding_constructs {
                let c = &bc.construct;
                if resolves_to_pool_ctor(
                    project,
                    options,
                    file_id,
                    &c.specifier,
                    &c.export_path,
                    c.target_file,
                ) {
                    let pool_id = PoolId {
                        file: file_id,
                        construct_offset: c.offset,
                    };
                    direct_pools.insert((file_id, bc.scope, bc.name.as_str()), pool_id);
                }
            }
            for site in &file.call_sites {
                calls_by_offset.insert((file_id, site.offset), site);
                if mapper_callback(site).is_some() {
                    mappers_by_offset
                        .entry((file_id, site.offset))
                        .or_default()
                        .push(site);
                }
            }
            for p in &file.parameters {
                params.insert((file_id, p.scope, p.name.as_str()), (p.owner, p.index));
            }
            for a in file.local_aliases.iter().chain(&file.written_aliases) {
                aliases.insert((file_id, a.scope, a.name.as_str()), &a.target);
            }
        }

        let mut resolver = Self {
            typed: super::typed_pools::build(project, options),
            project,
            options,
            direct_pools,
            calls_by_offset,
            mappers_by_offset,
            params,
            aliases,
            export_cache: RefCell::new(FxHashMap::default()),
            active_factories: RefCell::new(FxHashSet::default()),
            fields: FieldPools::default(),
        };
        // A field may start as a module pool or a factory result, so it comes last.
        resolver.fields = super::field_pools::build(&resolver);
        resolver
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
                if let Some(&pool_id) = self.direct_pools.get(&(file_id, *scope, name.as_str())) {
                    return ExprResolution::Pool(pool_id);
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
            ArgExpr::Call(call_offset) => {
                super::pool_factory::resolve_factory_call(self, file_id, *call_offset)
                    .map_or(ExprResolution::Other, ExprResolution::Pool)
            }
            ArgExpr::Member(inner, prop) => self.resolve_member_expr(file_id, inner, prop),
            ArgExpr::Field { class, name, at } => self
                .fields
                .read(file_id, *class, name, *at)
                .map_or(ExprResolution::Other, ExprResolution::Pool),
            ArgExpr::Array
            | ArgExpr::Object(_)
            | ArgExpr::Callable(_)
            | ArgExpr::Undefined
            | ArgExpr::Unknown => ExprResolution::Other,
        }
    }

    fn resolve_member_expr(&self, file_id: FileId, inner: &ArgExpr, prop: &str) -> ExprResolution {
        let ArgExpr::Local { scope: 0, name } = inner else {
            return ExprResolution::Other;
        };
        let Some(import) = self.project.file(file_id).imports.get(name.as_str()) else {
            if self.aliases.contains_key(&(file_id, 0, name.as_str()))
                || self.direct_pools.contains_key(&(file_id, 0, name.as_str()))
            {
                return ExprResolution::Other;
            }
            // A configured global has the same identity in every file. Real file
            // IDs are indices into the project, so reserve the maximum for globals.
            return self
                .options
                .global_pools
                .iter()
                .position(|path| path.split_once('.') == Some((name.as_str(), prop)))
                .map_or(ExprResolution::Other, |index| {
                    ExprResolution::Pool(PoolId {
                        file: FileId(u32::MAX),
                        construct_offset: index as u32,
                    })
                });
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
