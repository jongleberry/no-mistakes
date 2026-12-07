use super::model::{ArgExpr, FileId, ImportKind, PoolId};
use super::pools::{ExportResolution, PoolResolver};
use rustc_hash::FxHashSet;

impl<'a> PoolResolver<'a> {
    pub(super) fn resolve_module_binding(
        &self,
        file_id: FileId,
        name: &str,
        visited: &mut FxHashSet<(FileId, String)>,
    ) -> (ExportResolution, bool) {
        if !visited.insert((file_id, name.to_owned())) {
            return (ExportResolution::Missing, true);
        }
        if let Some(&pool_id) = self.direct_pools.get(&(file_id, 0, name)) {
            return (ExportResolution::Found(pool_id), false);
        }
        if let Some(import) = self.project.file(file_id).imports.get(name) {
            if import.kind != ImportKind::Namespace {
                let Some(target_file) = import.target_file else {
                    return (ExportResolution::Missing, false);
                };
                return self.resolve_export(target_file, &import.imported, visited);
            }
        }
        match self.aliases.get(&(file_id, 0, name)) {
            Some(ArgExpr::Local {
                scope: 0,
                name: target,
            }) => self.resolve_module_binding(file_id, target, visited),
            Some(ArgExpr::Call(call_offset)) => (
                super::pool_factory::resolve_factory_call(self, file_id, *call_offset)
                    .map_or(ExportResolution::Missing, ExportResolution::Found),
                false,
            ),
            _ => (ExportResolution::Missing, false),
        }
    }

    pub(super) fn resolve_export(
        &self,
        file_id: FileId,
        export_name: &str,
        visited: &mut FxHashSet<(FileId, String)>,
    ) -> (ExportResolution, bool) {
        let cache_key = (file_id, export_name.to_owned());
        if let Some(&cached) = self.export_cache.borrow().get(&cache_key) {
            return (cached, false);
        }
        let visit_key = (file_id, format!("export:{export_name}"));
        if !visited.insert(visit_key) {
            return (ExportResolution::Missing, true);
        }
        let (result, hit_cycle) = self.resolve_export_uncached(file_id, export_name, visited);
        if !hit_cycle {
            self.export_cache.borrow_mut().insert(cache_key, result);
        }
        (result, hit_cycle)
    }

    fn resolve_export_uncached(
        &self,
        file_id: FileId,
        export_name: &str,
        visited: &mut FxHashSet<(FileId, String)>,
    ) -> (ExportResolution, bool) {
        let file = self.project.file(file_id);
        if let Some(export) = file.exports.iter().find(|e| e.exported == export_name) {
            if let Some(reexport_file) = export.reexport_file {
                return self.resolve_export(reexport_file, &export.local, visited);
            }
            return self.resolve_module_binding(file_id, &export.local, visited);
        }
        if export_name == "default" || file.star_reexports.is_empty() {
            return (ExportResolution::Missing, false);
        }
        let mut matched: Option<PoolId> = None;
        let mut hit_cycle = false;
        for &star_file in &file.star_reexports {
            let mut branch_visited = visited.clone();
            let (res, branch_cycle) =
                self.resolve_export(star_file, export_name, &mut branch_visited);
            hit_cycle |= branch_cycle;
            match res {
                ExportResolution::Found(pool_id) => {
                    if matched.is_some_and(|prev| prev != pool_id) {
                        return (ExportResolution::Ambiguous, hit_cycle);
                    }
                    matched = Some(pool_id);
                }
                ExportResolution::Ambiguous => return (ExportResolution::Ambiguous, hit_cycle),
                ExportResolution::Missing => {}
            }
        }
        let res = matched.map_or(ExportResolution::Missing, ExportResolution::Found);
        (res, hit_cycle)
    }
}
