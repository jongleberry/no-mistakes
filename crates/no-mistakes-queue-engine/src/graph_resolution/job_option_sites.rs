use super::queue_origin::{imported_name, receiver_declaration};
use super::{local_queues, producers::resolved_binding};
use crate::extract::FileFacts;
use crate::extract_model::{JobOptionSite, LocalQueue, ProducerBinding};
use crate::types::QueueKey;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

struct ResolvedSite {
    queue_name: String,
    queue_file: Option<PathBuf>,
    declaration: Option<u32>,
    ambiguous_defaults: bool,
}

struct SiteResolveCtx<'a, R: ImportResolverFacade> {
    declaring_files: HashMap<&'a str, BTreeSet<&'a PathBuf>>,
    facts: &'a HashMap<PathBuf, FileFacts>,
    definitions: &'a HashMap<String, PathBuf>,
    resolver: &'a R,
    remapper: &'a dyn crate::PathRemapper,
}

pub(crate) fn resolve_job_option_sites<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    queue_defs: &HashMap<PathBuf, HashMap<String, String>>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let declaring_files = crate::factory_resolve::declaring_files(facts.iter());
    let ctx = SiteResolveCtx {
        declaring_files,
        facts,
        definitions,
        resolver,
        remapper,
    };
    let mut gaps = Vec::new();
    let mut slots = Vec::new();
    let mut unnamed = Vec::new();
    for (path, file) in facts.iter() {
        for (line, source) in &file.forwarding.namespace_calls {
            let target = |path: &Path, source: &str| {
                resolver
                    .resolve(source, path)
                    .and_then(|p| remapper.remap(&p))
            };
            let Some(module) = target(path, source) else {
                continue;
            };
            let Some(exports) = facts.get(&module) else {
                continue;
            };
            if !exports.queue_exports.is_empty()
                || exports.forwarding.namespace_sources.iter().any(|s| {
                    target(&module, s)
                        .and_then(|p| facts.get(&p))
                        .is_some_and(|f| !f.queue_exports.is_empty())
                })
            {
                gaps.push((path.clone(), *line));
            }
        }
        let local = local_queues(path, file, queue_defs, definitions, resolver, remapper);
        for (index, site) in file.job_option_sites.iter().enumerate() {
            if let Some(resolved) = ctx.resolve_site(path, file, site, &local) {
                slots.push((path.clone(), index, resolved));
            } else if let (Some(binding), Some(_)) = (&site.binding, &file.required_job_options) {
                let declared = receiver_declaration(facts, resolver, remapper, path, binding);
                unnamed.extend(declared.map(|declared| (path.clone(), index, declared)));
            }
        }
    }
    for (path, line) in gaps {
        if let Some(file) = facts.get_mut(&path) {
            if file.required_job_options.is_some() || file.unbounded_job_retention.is_some() {
                file.policy_notes.push((line, "Job options could not be judged because the receiver may be a queue from a module namespace. Import the queue by name.", crate::types::DiagnosticKind::PolicyNote));
            }
        }
    }
    for (path, index, resolved) in slots {
        if let Some(file) = facts.get_mut(&path) {
            let site = &mut file.job_option_sites[index];
            site.queue_file = resolved.queue_file;
            site.queue_name = Some(resolved.queue_name);
            site.declaration = resolved.declaration;
            site.ambiguous_defaults = resolved.ambiguous_defaults;
        }
    }
    for (path, index, declared) in unnamed {
        if let Some(file) = facts.get_mut(&path) {
            file.job_option_sites[index].unnamed_queue = Some(declared);
        }
    }
}

impl<R: ImportResolverFacade> SiteResolveCtx<'_, R> {
    fn resolve_site(
        &self,
        path: &Path,
        file: &FileFacts,
        site: &JobOptionSite,
        local: &HashMap<String, QueueKey>,
    ) -> Option<ResolvedSite> {
        if let Some(ProducerBinding::Local(declaration)) = &site.binding {
            if let Some(LocalQueue::Known(name)) = file.queue_declarations.get(declaration) {
                return Some(ResolvedSite {
                    queue_name: name.clone(),
                    queue_file: Some(path.to_path_buf()),
                    declaration: Some(*declaration),
                    ambiguous_defaults: false,
                });
            }
        }
        let key = site
            .queue_name
            .as_ref()
            .map(|name| QueueKey {
                queue_file: self
                    .definitions
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| path.to_path_buf()),
                queue_name: name.clone(),
            })
            .or_else(|| {
                resolved_binding(
                    local,
                    self.facts,
                    self.resolver,
                    self.remapper,
                    path,
                    site.binding.as_ref()?,
                    self.definitions,
                )
            })?;
        let Some(paths) = self.declaring_files.get(key.queue_name.as_str()) else {
            return Some(ResolvedSite {
                queue_name: key.queue_name,
                queue_file: Some(key.queue_file),
                declaration: None,
                ambiguous_defaults: false,
            });
        };
        if paths.len() == 1 {
            return Some(ResolvedSite {
                queue_name: key.queue_name,
                queue_file: Some((*paths.first().expect("single declaring file")).clone()),
                declaration: None,
                ambiguous_defaults: false,
            });
        }
        let origin = local_named_origin(path, file, site.binding.as_ref(), &key.queue_name)
            .or_else(|| {
                imported_name(file, site.binding.as_ref()?)
                    .and_then(|binding| {
                        crate::factory_resolve::lookup_queue_origin(
                            self.facts,
                            self.resolver,
                            self.remapper,
                            path,
                            binding,
                        )
                    })
                    .filter(|origin| origin.queue_name == key.queue_name)
                    .map(|origin| origin.path)
            });
        if let Some(definition) = origin.as_ref().and_then(|origin| paths.get(origin)) {
            Some(ResolvedSite {
                queue_name: key.queue_name,
                queue_file: Some((*definition).clone()),
                declaration: None,
                ambiguous_defaults: false,
            })
        } else {
            Some(ResolvedSite {
                queue_name: key.queue_name,
                queue_file: None,
                declaration: None,
                ambiguous_defaults: true,
            })
        }
    }
}

fn local_named_origin(
    path: &Path,
    file: &FileFacts,
    binding: Option<&ProducerBinding>,
    queue_name: &str,
) -> Option<PathBuf> {
    let ProducerBinding::Named(name) = binding? else {
        return None;
    };
    (file.queue_bindings.get(name).map(String::as_str) == Some(queue_name))
        .then(|| path.to_path_buf())
}
