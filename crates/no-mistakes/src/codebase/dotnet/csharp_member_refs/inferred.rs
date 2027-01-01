use super::{
    clean_ident,
    initializer::{
        possible::{arguments, generic_return},
        value_type, Candidate,
    },
    HashMap, Node, Visibility,
};

pub(super) fn field(node: Node<'_>, name: &str, ty: &str, visibility: &mut Visibility) {
    if visibility.parts.is_empty() {
        return;
    }
    let Some(field) = node.parent().filter(|n| n.kind() == "field_declaration") else {
        return;
    };
    if let Some(owner) = field.parent().and_then(|body| body.parent()) {
        if visibility.parts.contains_key(&owner.start_byte()) {
            visibility
                .fields
                .push((owner.start_byte(), name.into(), ty.into()));
        }
    }
}

#[derive(Default)]
pub(super) struct Factories<'a> {
    pub(super) constructions: super::retention::Constructions,
    pub(super) aliases: HashMap<String, Vec<(Node<'a>, String)>>,
    methods: HashMap<(usize, &'a str), Vec<Node<'a>>>,
    pub(super) declared: HashMap<&'a str, Vec<(Node<'a>, Node<'a>)>>,
    pub(super) locals: HashMap<&'a str, Vec<(Node<'a>, Candidate<'a>)>>,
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
            if node
                .named_children(&mut node.walk())
                .any(|child| child.kind() == "modifier" && &source[child.byte_range()] == "static")
            {
                for awaited in [false, true] {
                    if let (Some(owner_name), Some(result)) = (
                        owner.child_by_field_name("name"),
                        value_type(ty, source, awaited),
                    ) {
                        visibility.static_returns.push((
                            clean_ident(owner_name, source),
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
    ) {
        if expr.kind() != "identifier" {
            return;
        }
        let locals = self.locals.get(&source[expr.byte_range()]);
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
                    visibility
                        .reads
                        .push((owner, clean_ident(expr, source), member.into()));
                }
                self.follow(expr, scope, owner, source, member, visibility);
                break;
            }
            scope = cursor;
            cursor = parent;
        }
    }
    pub(super) fn record_return(
        &self,
        method: Node<'a>,
        awaited: bool,
        owner: usize,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
    ) {
        let call = method;
        let method = if method
            .child_by_field_name("expression")
            .is_some_and(|q| q.kind() == "this")
        {
            method.child_by_field_name("name").unwrap_or(method)
        } else {
            method
        };
        if method.kind() == "member_access_expression" {
            if let (Some(qualifier), Some(name)) = (
                method.child_by_field_name("expression"),
                method.child_by_field_name("name"),
            ) {
                if qualifier.kind() == "identifier" {
                    visibility.factory_reads.push((
                        clean_ident(qualifier, source),
                        clean_ident(method_name(name), source),
                        awaited,
                        member.into(),
                        arguments(call, source),
                    ));
                }
            }
            return;
        }
        for ty in self
            .methods
            .get(&(owner, &source[method_name(method).byte_range()]))
            .into_iter()
            .flatten()
        {
            if let Some(name) = value_type(*ty, source, awaited) {
                if generic_return(*ty, &name, source) {
                    visibility.inferred.extend(
                        arguments(call, source)
                            .into_iter()
                            .map(|ty| (ty, member.into())),
                    );
                } else {
                    visibility.inferred.insert((name, member.into()));
                }
            }
        }
    }
}

fn method_name(node: Node<'_>) -> Node<'_> {
    if node.kind() == "generic_name" {
        node.named_child(0).unwrap_or(node)
    } else {
        node
    }
}
