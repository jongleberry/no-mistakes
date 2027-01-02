use crate::codebase::lang_frontends::declaration_lines::unzip_declaration_records;
use std::path::{Path, PathBuf};

use super::csharp_text_refs::{extract_methods, extract_references};
use super::{
    csharp_attributes::collect_attribute_flags_from_tree,
    csharp_declarations::{extract_csharp_declarations, mask_ranges_in_source, parse_csharp_tree},
    csharp_exports::extract_export_facts,
    csharp_http,
    csharp_member_refs::extract_csharp_member_refs,
    csharp_namespaces, DotnetFileFacts,
};

pub(crate) fn parse_csharp_file_with_sources(
    path: &Path,
    project: Option<PathBuf>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    include_invocations: super::InvocationDemand<'_>,
    include_exports: bool,
    include_member_refs: bool,
) -> Option<DotnetFileFacts> {
    use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
    let source = match sources {
        Some(store) => read_or_record(path, SourceLanguage::Csharp, store)?,
        // Standalone callers record the failure in DotnetFacts.
        // ast-grep-ignore: no-discarded-source-read
        None => crate::codebase::ts_source::SourceStore::read_any_encoding(None, path).ok()?,
    };
    let tree = crate::perf_trace::trace("dotnet.parse", || parse_csharp_tree(&source));
    let ns_facts = csharp_namespaces::extract(&tree, &source);
    let code_mask = crate::codebase::rules::csharp_code_mask(&source);
    let mut member_scan = Vec::new();
    let mut csharp_decls = crate::perf_trace::trace("dotnet.csharp_declarations", || {
        extract_csharp_declarations(
            &tree,
            &source,
            include_member_refs.then_some(&mut member_scan),
        )
    });
    let (declarations, declaration_lines, declaration_kinds) =
        unzip_declaration_records(csharp_decls.records);
    // The lexical mask preserves byte positions. Consume it after extracting
    // method names so reference matching needs no second lexical scan.
    let methods = extract_methods(&code_mask);
    let refs_source = mask_ranges_in_source(code_mask, &csharp_decls.mask_ranges);
    let references = extract_references(&refs_source);
    let file_reads = super::csharp_file_reads::extract_csharp_file_reads(&tree, &source);
    let (member_refs, receiver_refs) = if include_member_refs {
        crate::perf_trace::trace("dotnet.csharp_member_refs", || {
            extract_csharp_member_refs(
                &tree,
                &source,
                &mut csharp_decls.visibility,
                &member_scan,
                &csharp_decls.type_declarations,
            )
        })
    } else {
        Default::default()
    };
    let invocations = if include_invocations.required(csharp_decls.has_extension) {
        super::csharp_invocations::extract_csharp_invocations(&tree, &source)
    } else {
        Default::default()
    };
    let attributes = collect_attribute_flags_from_tree(&tree, &source);
    let routes = csharp_http::extract_http_route_facts_from_tree(&tree, &source);
    let route_handlers = crate::codebase::lang_frontends::route_pairs_from_facts(&routes);
    let http_call_facts =
        crate::codebase::lang_frontends::extract_dotnet_facts_from_tree(&tree, &source);
    let http_calls = crate::codebase::lang_frontends::call_paths_from_facts(&http_call_facts);
    let mut file = DotnetFileFacts {
        path: path.to_path_buf(),
        project,
        uncertain_resolution_projects: Default::default(),
        namespaces: ns_facts.namespaces,
        usings: ns_facts.usings,
        global_usings: ns_facts.global_usings,
        declarations,
        declaration_lines,
        declaration_kinds,
        visibility: csharp_decls.visibility,
        member_owners: csharp_decls.member_owners,
        member_refs,
        file_reads,
        receiver_refs,
        type_declarations: csharp_decls.type_declarations,
        type_identities: Default::default(),
        member_types: csharp_decls.member_types,
        references,
        has_test_methods: false,
        test_classes: Default::default(),
        filter_blocker: attributes.filter_blocker,
        is_support: attributes.is_support,
        has_assembly_attribute: attributes.has_assembly,
        attributes: attributes.imports,
        methods,
        route_handlers,
        routes,
        http_calls,
        http_call_facts,
        has_extension: csharp_decls.has_extension,
        invocations,
        exports: if include_exports {
            extract_export_facts(&tree, &source)
        } else {
            Default::default()
        },
        has_parse_error: tree.root_node().has_error(),
    };
    if file.project.is_none() {
        super::csharp_attributes::resolve_pending(&mut file, &[], &Default::default());
    }
    Some(file)
}

pub(super) fn is_csharp_file_gutted(tree: &tree_sitter::Tree, source: &str) -> bool {
    let ns = csharp_namespaces::extract(tree, source);
    let decls = extract_csharp_declarations(tree, source, None);
    let code_mask = crate::codebase::rules::csharp_code_mask(source);
    let methods = extract_methods(&code_mask);
    let refs_source = mask_ranges_in_source(code_mask, &decls.mask_ranges);
    // Evaluate every emptiness check unconditionally to match the original
    // gutted-file check and avoid untestable short-circuit branches.
    [
        decls.records.is_empty(),
        ns.usings.is_empty(),
        ns.global_usings.is_empty(),
        extract_references(&refs_source).is_empty(),
        methods.is_empty(),
        ns.namespaces.is_empty(),
    ]
    .into_iter()
    .all(|empty| empty)
}
