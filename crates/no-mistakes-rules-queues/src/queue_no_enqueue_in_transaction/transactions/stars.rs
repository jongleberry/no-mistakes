use super::super::analyze::Context;
use super::super::host::{ConfiguredModule, TransactionRuleHost};
use super::super::reexports::{configured_files, unrelated_star};
use crate::call_graph::{CallSiteView, KnownTargetRef};

use no_mistakes_ts_facts::fx::FxHashSet;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// Configuration names resolve in the caller's project. Share the result
/// across star calls in this file, including a failure to prove identity.
#[derive(Default)]
pub(super) struct ModuleFiles(OnceCell<Option<FxHashSet<PathBuf>>>);

impl ModuleFiles {
    fn resolve<H: TransactionRuleHost>(
        ctx: &Context<'_, H>,
        from: &Path,
    ) -> Option<FxHashSet<PathBuf>> {
        let mut files = FxHashSet::default();
        for &(spec, export) in ctx.targets.transactions.keys().chain(&ctx.targets.begins) {
            match ctx.host.configured_module(from, spec) {
                ConfiguredModule::File(path) => {
                    files.extend(configured_files(ctx, &path, export)?);
                    files.insert(path);
                }
                ConfiguredModule::External => {}
                ConfiguredModule::Unknown => return None,
            }
        }
        Some(files)
    }

    pub(super) fn unrelated<H: TransactionRuleHost>(
        &self,
        ctx: &Context<'_, H>,
        site: &H::Site,
        (module, export): (&str, &str),
    ) -> bool {
        let head = export.split_once('.').map_or(export, |(head, _)| head);
        site.targets().any(|candidate| {
            let KnownTargetRef::ModuleExport {
                repository_target: Some((file, _)),
                ..
            } = candidate.target
            else {
                return false;
            };
            self.0
                .get_or_init(|| Self::resolve(ctx, site.file()))
                .as_ref()
                .is_some_and(|files| {
                    !files.contains(file) && unrelated_star(ctx, site.file(), module, head, files)
                })
        })
    }
}
