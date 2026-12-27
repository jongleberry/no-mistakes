use super::{follow, FileFacts};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn binding_queue<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &str,
    definitions: &HashMap<String, PathBuf>,
) -> Option<crate::types::QueueKey> {
    let queue_name = follow::lookup(
        facts,
        resolver,
        remapper,
        path,
        binding,
        follow::Want::Queue,
    )?;
    Some(crate::types::QueueKey {
        queue_file: definitions.get(&queue_name)?.clone(),
        queue_name,
    })
}
