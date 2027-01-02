use crate::fx::FxHashMap;
mod returns;
use super::{
    clean_ident,
    initializer::{possible::generic_return, value_type, Candidate},
    Node, Visibility,
};

pub(super) fn field(
    node: Node<'_>,
    ty_node: Node<'_>,
    name: &str,
    ty: &str,
    source: &str,
    visibility: &mut Visibility,
) {
    if visibility.parts.is_empty() {
        return;
    }
    let Some(field) = node.parent().filter(|n| n.kind() == "field_declaration") else {
        return;
    };
    let mut parent = field.parent();
    while let Some(p) = parent {
        if p.kind() == "declaration_list" {
            parent = p.parent();
            break;
        }
        if !matches!(p.kind(), "preproc_if" | "preproc_elif" | "preproc_else") {
            return;
        }
        parent = p.parent();
    }
    if let Some(owner) = parent {
        if visibility.parts.contains_key(&owner.start_byte()) {
            if super::shadow::is_type_parameter(ty, owner, source) {
                return;
            }
            let Some((type_id, global_qualified)) =
                crate::codebase::dotnet::csharp_declarations::type_identity(ty_node, source)
            else {
                return;
            };
            visibility
                .fields
                .push(crate::codebase::dotnet::csharp_declarations::PartialField {
                    owner_offset: owner.start_byte(),
                    name: name.into(),
                    type_id,
                    global_qualified,
                    is_static: super::shadow::has_static_modifier(field, source),
                    conditional: super::shadow::is_conditional(field),
                });
        }
    }
}

#[derive(Default)]
pub(super) struct Factories<'a> {
    pub(super) constructions: super::retention::Constructions,
    pub(super) aliases: FxHashMap<String, Vec<(Node<'a>, String)>>,
    methods: FxHashMap<(usize, &'a str), Vec<Node<'a>>>,
    pub(super) declared: FxHashMap<&'a str, Vec<(Node<'a>, Node<'a>)>>,
    pub(super) locals: FxHashMap<&'a str, Vec<(Node<'a>, Candidate<'a>)>>,
}

impl<'a> Factories<'a> {
    pub(super) fn method(&mut self, node: Node<'a>, source: &'a str, visibility: &mut Visibility) {
        let Some(owner) = node.parent().and_then(|body| body.parent()) else {
            return;
        };
        if let (Some(name), Some(ty)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("returns"),
        ) {
            let static_owner = node
                .named_children(&mut node.walk())
                .any(|child| child.kind() == "modifier" && &source[child.byte_range()] == "static")
                .then(|| {
                    owner
                        .child_by_field_name("name")
                        .map(|n| clean_ident(n, source))
                })
                .flatten();
            // Partial identities include namespace, nesting and arity. Keep
            // simple names for explicitly qualified static calls.
            for key in static_owner
                .iter()
                .chain(visibility.parts.get(&owner.start_byte()))
            {
                for awaited in [false, true] {
                    if let Some(result) = value_type(ty, source, awaited) {
                        visibility.factory_returns.push((
                            key.clone(),
                            clean_ident(name, source),
                            awaited,
                            (!generic_return(ty, &result, source)).then_some(result),
                        ));
                    }
                }
            }
            self.methods
                .entry((owner.start_byte(), &source[name.byte_range()]))
                .or_default()
                .push(ty);
        }
    }

    pub(super) fn declaration(&mut self, node: Node<'a>, name: &'a str, ty: Node<'a>) {
        self.declared.entry(name).or_default().push((node, ty));
    }

    pub(super) fn initializer(
        &mut self,
        node: Node<'a>,
        name: &'a str,
        candidates: Vec<Candidate<'a>>,
    ) {
        if !candidates.is_empty() {
            self.locals
                .entry(name)
                .or_default()
                .extend(candidates.into_iter().map(|c| (node, c)));
        }
    }

    pub(super) fn record(
        &self,
        expr: Node<'a>,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
        this_qualified: bool,
    ) {
        if expr.kind() != "identifier" {
            return;
        }
        let locals = (!this_qualified)
            .then(|| self.locals.get(&source[expr.byte_range()]))
            .flatten();
        if locals.is_none() && visibility.parts.is_empty() {
            return;
        }
        let mut cursor = expr;
        let mut scope = expr;
        while let Some(parent) = cursor.parent() {
            if matches!(
                parent.kind(),
                "class_declaration"
                    | "struct_declaration"
                    | "record_declaration"
                    | "interface_declaration"
                    | "compilation_unit"
            ) {
                let owner = parent.start_byte();
                if parent.kind() == "compilation_unit" {
                    scope = parent;
                }
                if visibility.parts.contains_key(&owner) {
                    let in_static = super::shadow::in_static_context(expr, parent, source);
                    let record_read = if this_qualified {
                        !in_static
                    } else {
                        !super::shadow::is_shadowed_by_local(expr, parent, source)
                    };
                    if record_read {
                        visibility.reads.push(
                            crate::codebase::dotnet::csharp_declarations::PartialRead {
                                owner_offset: owner,
                                receiver: clean_ident(expr, source),
                                member: member.into(),
                                in_static,
                            },
                        );
                    }
                }
                if !this_qualified {
                    self.follow(expr, scope, owner, source, member, visibility);
                }
                break;
            }
            scope = cursor;
            cursor = parent;
        }
    }
}
