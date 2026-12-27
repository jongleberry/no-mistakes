use super::{TerraformFactMap, TerraformFileFacts, TfBlockKind};

pub(super) fn build_fact_map(file_facts: Vec<TerraformFileFacts>) -> TerraformFactMap {
    let mut facts = TerraformFactMap::default();
    for file in file_facts
        .into_iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
    {
        facts
            .files_by_module
            .entry(file.module_dir.clone())
            .or_default()
            .insert(file.path.clone());
        for block in &file.blocks {
            facts
                .declarations
                .entry(block.addr.clone())
                .or_default()
                .insert(file.path.clone());
            match block.kind {
                TfBlockKind::Output => {
                    facts
                        .outputs_by_module
                        .entry(file.module_dir.clone())
                        .or_default()
                        .insert(block.name.clone());
                }
                TfBlockKind::Module => {
                    if let Some(source) = &block.module_source_dir {
                        facts
                            .module_sources
                            .insert(block.addr.clone(), source.clone());
                    }
                }
                _ => {}
            }
        }
        for reference in &file.references {
            facts
                .refs_to
                .entry(reference.to_addr.clone())
                .or_default()
                .push(reference.clone());
        }
        facts.files.insert(file.path.clone(), file);
    }
    for refs in facts.refs_to.values_mut() {
        refs.sort();
        refs.dedup();
    }
    facts
}
