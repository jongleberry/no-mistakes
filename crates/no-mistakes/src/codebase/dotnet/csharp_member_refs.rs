mod binding_scope;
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
use legacy::{access_parts, clean_ident, extract_type_name, record_static_using};
use receiver_shape::{receiver_shape, ReceiverShape};
use std::collections::BTreeSet;
use tree_sitter::{Node, Tree};

pub(super) fn extract_csharp_member_refs<'tree>(
    tree: &'tree Tree,
    source: &'tree str,
    visibility: &mut Visibility,
    scan_nodes: &[Node<'tree>],
    types: &[CSharpTypeDeclaration],
) -> (BTreeSet<(String, String)>, BTreeSet<DotnetReceiverRef>) {
    let mut typed_bindings = typed_bindings::TypedBindings::default();
    let mut static_usings = BTreeSet::new();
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
                "parameter" | "property_declaration" | "declaration_pattern" => {
                    if node.kind() == "declaration_pattern" {
                        typed_bindings.record_pattern(node, source);
                    } else {
                        typed_bindings.record_typed_name(node, source);
                    }
                }
                "foreach_statement" => typed_bindings.push_foreach(node),
                "using_directive" => record_static_using(node, source, &mut static_usings),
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
            let invoked = node
                .parent()
                .is_some_and(|parent| parent.kind() == "invocation_expression");
            let shape =
                if invoked || matches!(expr.kind(), "identifier" | "object_creation_expression") {
                    receiver_shape(expr, source, &typed_bindings, types)
                } else {
                    ReceiverShape::Unknown
                };
            match shape {
                ReceiverShape::Direct(shape) if shape.is_dynamic() => {
                    receiver_refs.insert(DotnetReceiverRef {
                        member: member.to_string(),
                        receiver: DotnetReceiver::Unknown,
                    });
                }
                ReceiverShape::Direct(shape) => {
                    refs.insert((shape.canonical_name(), member.to_string()));
                }
                ReceiverShape::Chain(root, path) => {
                    receiver_refs.insert(DotnetReceiverRef {
                        member: member.to_string(),
                        receiver: DotnetReceiver::Chain {
                            root: root.canonical_name(),
                            path,
                        },
                    });
                }
                ReceiverShape::Member {
                    owner,
                    member: receiver_member,
                    path,
                    type_fallback,
                } => {
                    receiver_refs.insert(DotnetReceiverRef {
                        member: member.to_string(),
                        receiver: DotnetReceiver::Member {
                            owner,
                            member: receiver_member,
                            path,
                            type_fallback,
                        },
                    });
                }
                ReceiverShape::Unknown => {
                    if invoked && !factory_reads.is_empty() {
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
                    } else if invoked && !inferred_factory {
                        receiver_refs.insert(DotnetReceiverRef {
                            member: member.to_string(),
                            receiver: DotnetReceiver::Unknown,
                        });
                    }
                }
            }
        }
    });
    static_imports::collect(tree, source, &static_usings, &mut refs);
    (refs, receiver_refs)
}
