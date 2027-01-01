#[path = "helpers_export.rs"]
mod helpers_export;

use super::entry_map::{EntryMap, PathIndex};
use super::model::{ArgExpr, CallSite, CallableKey, FileId, ProjectProjection};
use super::options::{CompiledOptions, CompiledTransactionFactory, TransactionHelperSlots};
pub(super) use helpers_export::{resolve_module_callable, resolve_repo_export};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ResolvedExportTarget {
    Callable(CallableKey),
    Package(String, String),
    FileExport(FileId, String),
}

pub(super) struct HelperResolver {
    helpers: EntryMap<TransactionHelperSlots>,
    factories: EntryMap<CompiledTransactionFactory>,
}

impl HelperResolver {
    pub(super) fn build(project: &ProjectProjection, options: &CompiledOptions) -> Self {
        let paths = PathIndex::build(project);
        Self {
            helpers: EntryMap::build(project, &paths, &options.transaction_helpers),
            factories: EntryMap::build(project, &paths, &options.transaction_factories),
        }
    }

    pub(super) fn resolve(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        site: &CallSite,
    ) -> Option<TransactionHelperSlots> {
        self.helpers.resolve(project, file_id, site).copied()
    }

    /// Whether `site` is a configured helper running the callback it was given.
    pub(super) fn runs_own_callback(
        &self,
        project: &ProjectProjection,
        file: FileId,
        site: &CallSite,
    ) -> bool {
        let (Some(caller_id), ArgExpr::Local { scope, name }) = (site.caller_id, &site.callee_expr)
        else {
            return false;
        };
        let key = CallableKey {
            file,
            callable_id: caller_id,
        };
        self.helpers.definition_value(key).is_some_and(|slots| {
            project.file(file).parameters.iter().any(|param| {
                param.owner == caller_id
                    && param.index == slots.callback_argument
                    && param.scope == *scope
                    && param.name == *name
            })
        })
    }

    pub(super) fn shared_pool(&self, first: CallableKey, next: CallableKey) -> bool {
        let pool = |key| self.factories.definition_value(key)?.pool.as_deref();
        pool(first).is_some_and(|name| pool(next) == Some(name))
    }

    pub(super) fn resolve_factory(
        &self,
        project: &ProjectProjection,
        file_id: FileId,
        site: &CallSite,
    ) -> Option<&CompiledTransactionFactory> {
        self.factories.resolve(project, file_id, site)
    }
}

pub(super) fn is_relative_specifier(spec: &str) -> bool {
    spec.starts_with("./") || spec.starts_with("../") || spec.starts_with('/')
}
