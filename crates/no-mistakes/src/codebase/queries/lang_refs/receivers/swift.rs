use super::Index;
use crate::codebase::swift::types::SwiftPropertyOwner;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::Path;

mod scope;
use scope::{
    find_ambiguous_owners, index_targets, is_qualified_for, is_same_target,
    is_shadowed_by_target_type, local_owner, module_import, vis_allows, OwnerKey, TargetKey,
    TargetOwner,
};

struct SwiftReadContext<'a> {
    target: &'a SwiftFileFacts,
    module: Option<&'a str>,
    target_owners: &'a [TargetOwner<'a>],
    file_targets: &'a FxHashMap<&'a Path, Vec<TargetOwner<'a>>>,
    target_types: &'a FxHashMap<TargetKey<'a>, FxHashSet<&'a str>>,
    ambiguous: &'a FxHashSet<OwnerKey<'a>>,
    properties: &'a FxHashMap<&'a str, Vec<&'a SwiftPropertyOwner>>,
}

pub(super) fn collect(facts: &SwiftFactMap, declaration: &Path, index: &mut Index) {
    let target = &facts.files[declaration];
    if target.property_owners.is_empty() {
        return;
    }
    let visible = crate::codebase::dependencies::graph::swift_reference_scope(facts);
    let module = target.target.as_deref();
    let (file_targets, target_types) = index_targets(facts);
    let target_owners = file_targets
        .get(declaration)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let ambiguous = find_ambiguous_owners(facts, declaration, target, target_owners, &file_targets);
    let mut properties = FxHashMap::<&str, Vec<&SwiftPropertyOwner>>::default();
    for prop in &target.property_owners {
        properties
            .entry(local_owner(&prop.owner, module))
            .or_default()
            .push(prop);
    }
    let ctx = SwiftReadContext {
        target,
        module,
        target_owners,
        file_targets: &file_targets,
        target_types: &target_types,
        ambiguous: &ambiguous,
        properties: &properties,
    };
    for (path, file) in &facts.files {
        if path != declaration && visible(path, declaration) {
            ctx.collect_file_reads(path, file, index);
        }
    }
}

impl SwiftReadContext<'_> {
    fn collect_file_reads(&self, path: &Path, file: &SwiftFileFacts, index: &mut Index) {
        let file_owners = self
            .file_targets
            .get(path)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let same_target = is_same_target(self.target, file, self.target_owners, file_owners);
        let same_package = self
            .target_owners
            .iter()
            .any(|(pkg, _, _)| file_owners.iter().any(|(other, _, _)| pkg == other));
        let (imports_module, testable) = module_import(self.module, file, file_owners);
        if !same_target && !imports_module {
            return;
        }
        for (ty, reads) in &file.extension_reads {
            if !same_target
                && !is_qualified_for(ty, self.module)
                && is_shadowed_by_target_type(ty, file_owners, self.target_types)
            {
                continue;
            }
            let Some(props) = self.properties.get(local_owner(ty, self.module)) else {
                continue;
            };
            for (name, is_static) in reads {
                for prop in props
                    .iter()
                    .filter(|p| p.name == *name && p.is_static == *is_static)
                {
                    if !same_target && !vis_allows(prop.vis, same_package, testable) {
                        continue;
                    }
                    let key: OwnerKey<'_> = (
                        local_owner(&prop.owner, self.module),
                        &prop.name,
                        prop.is_static,
                    );
                    let proven = !file.has_parse_error
                        && !self.target.has_parse_error
                        && !self.ambiguous.contains(&key);
                    let map = if proven {
                        &mut index.proven
                    } else {
                        &mut index.callers
                    };
                    map.entry(name.clone())
                        .or_default()
                        .insert(path.to_path_buf());
                }
            }
        }
    }
}
