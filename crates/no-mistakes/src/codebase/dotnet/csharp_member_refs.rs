mod binding_scope;
mod expression;
mod inferred;
mod initializer;
mod legacy;
mod lexical_scope;
mod local;
mod receiver_shape;
mod retention;
mod static_imports;
mod typed_bindings;
mod value_shape;
use super::csharp_declarations::Visibility;
use super::type_model::{CSharpTypeDeclaration, DotnetReceiver, DotnetReceiverRef};
use legacy::{access_parts, clean_ident, extract_type_name};
use receiver_shape::{receiver_shape, ReceiverShape};
use std::collections::BTreeSet;
use tree_sitter::{Node, Tree};

// Keep the declaration walk and the receiver scan on the same set of bindings.
pub(super) fn is_typed_declaration(kind: &str) -> bool {
    matches!(
        kind,
        "parameter"
            | "receiver_parameter"
            // The C# grammar puts a params array's name and type on the list.
            | "parameter_list"
            | "bracketed_parameter_list"
            | "property_declaration"
            | "declaration_pattern"
            | "recursive_pattern"
            | "catch_declaration"
            | "declaration_expression"
    )
}

pub(super) fn extract_csharp_member_refs<'tree>(
    tree: &'tree Tree,
    source: &'tree str,
    visibility: &mut Visibility,
    scan_nodes: &[Node<'tree>],
    types: &[CSharpTypeDeclaration],
) -> (BTreeSet<(String, String)>, BTreeSet<DotnetReceiverRef>) {
    let mut typed_bindings = typed_bindings::TypedBindings::default();
    let mut imports = static_imports::Imports::default();
    let mut accesses = Vec::new();
    let mut factories = inferred::Factories::default();
    crate::perf_trace::trace("dotnet.csharp_member_refs.scan", || {
        for node in scan_nodes.iter().copied() {
            match node.kind() {
                "member_access_expression" | "conditional_access_expression" => accesses.push(node),
                "method_declaration" => factories.method(node, source, visibility),
                "variable_declaration" => {
                    local::record_var_decl(
                        node,
                        source,
                        visibility,
                        &mut factories,
                        &mut typed_bindings,
                    );
                }
                kind if is_typed_declaration(kind) => {
                    typed_bindings.record_typed_name(node, source);
                }
                "query_expression" => typed_bindings.record_query(node, source),
                "foreach_statement" => typed_bindings.push_foreach(node),
                "using_directive" => imports.record(node, source, visibility),
                _ => {}
            }
        }
        typed_bindings.finish(source);
    });
    let mut refs = BTreeSet::new();
    let mut receiver_refs = BTreeSet::new();
    crate::perf_trace::trace("dotnet.csharp_member_refs.accesses", || {
        for node in accesses {
            let Some((expr, member)) = access_parts(node, source) else {
                continue;
            };
            factories
                .constructions
                .retain(expr, source, member, visibility);
            factories.alias_refs(expr, source, member, &mut refs);
            let factory_reads_before = visibility.factory_reads.len();
            let inferred_factory = factories.record(expr, source, member, visibility);
            let factory_reads = visibility.factory_reads[factory_reads_before..].to_vec();
            match receiver_shape(expr, source, &typed_bindings, types) {
                ReceiverShape::Direct(shape) if shape.is_dynamic() => {
                    receiver_refs.insert(DotnetReceiverRef {
                        member: member.to_string(),
                        receiver: DotnetReceiver::Unknown,
                    });
                }
                ReceiverShape::Direct(shape) => {
                    refs.insert((
                        imports.expand(expr, shape.canonical_name()),
                        member.to_string(),
                    ));
                }
                ReceiverShape::Chain(root, path) => {
                    receiver_refs.insert(DotnetReceiverRef {
                        member: member.to_string(),
                        receiver: DotnetReceiver::Chain {
                            root: imports.expand(expr, root.canonical_name()),
                            path,
                        },
                    });
                }
                ReceiverShape::Member {
                    owner,
                    member: receiver_member,
                    path,
                } => {
                    receiver_refs.insert(DotnetReceiverRef {
                        member: member.to_string(),
                        receiver: DotnetReceiver::Member {
                            owner,
                            alias: imports.alias(expr, &receiver_member).map(str::to_owned),
                            member: receiver_member,
                            path,
                        },
                    });
                }
                ReceiverShape::Unknown => {
                    if !factory_reads.is_empty() {
                        receiver_refs.extend(factory_reads.into_iter().map(
                            |(owner, method, awaited, _, arguments)| DotnetReceiverRef {
                                member: member.to_string(),
                                receiver: DotnetReceiver::Factory {
                                    owner,
                                    method,
                                    awaited,
                                    arguments,
                                },
                            },
                        ));
                    } else if !inferred_factory {
                        receiver_refs.insert(DotnetReceiverRef {
                            member: member.to_string(),
                            receiver: DotnetReceiver::Unknown,
                        });
                    }
                }
            }
        }
    });
    static_imports::collect(tree, source, &imports.owners, &mut refs);
    (refs, receiver_refs)
}
