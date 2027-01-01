use super::{clean_ident, extract_type_name, HashMap, Node, Visibility};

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
    methods: HashMap<(usize, &'a str), Vec<Node<'a>>>,
    locals: HashMap<&'a str, Vec<(Node<'a>, Node<'a>)>>,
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
            if ty.kind() == "identifier"
                && node.named_children(&mut node.walk()).any(|child| {
                    child.kind() == "modifier" && &source[child.byte_range()] == "static"
                })
            {
                if let Some(owner_name) = owner.child_by_field_name("name") {
                    visibility.static_returns.push((
                        clean_ident(owner_name, source),
                        clean_ident(name, source),
                        clean_ident(ty, source),
                    ));
                }
            }
            self.methods
                .entry((owner.start_byte(), &source[name.byte_range()]))
                .or_default()
                .push(ty);
        }
    }

    pub(super) fn initializer(&mut self, node: Node<'a>, source: &'a str) {
        let Some(call) = node
            .named_child(1)
            .filter(|c| c.kind() == "invocation_expression")
        else {
            return;
        };
        let Some(method) = call
            .child_by_field_name("function")
            .filter(|c| matches!(c.kind(), "identifier" | "member_access_expression"))
        else {
            return;
        };
        if let Some(name) = node.child_by_field_name("name") {
            self.locals
                .entry(&source[name.byte_range()])
                .or_default()
                .push((node, method));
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
                "class_declaration" | "struct_declaration" | "record_declaration"
            ) {
                let owner = parent.start_byte();
                if visibility.parts.contains_key(&owner) {
                    visibility
                        .reads
                        .push((owner, clean_ident(expr, source), member.into()));
                }
                for (binding, method) in locals.into_iter().flatten() {
                    if !scope.byte_range().contains(&binding.start_byte())
                        || binding.end_byte() > expr.start_byte()
                    {
                        continue;
                    }
                    self.record_return(*method, owner, source, member, visibility);
                }
                break;
            }
            scope = cursor;
            cursor = parent;
        }
    }
    fn record_return(
        &self,
        method: Node<'a>,
        owner: usize,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
    ) {
        if method.kind() == "member_access_expression" {
            if let (Some(qualifier), Some(name)) = (
                method.child_by_field_name("expression"),
                method.child_by_field_name("name"),
            ) {
                if qualifier.kind() == "identifier" {
                    visibility.factory_reads.push((
                        clean_ident(qualifier, source),
                        clean_ident(name, source),
                        member.into(),
                    ));
                }
            }
            return;
        }
        for ty in self
            .methods
            .get(&(owner, &source[method.byte_range()]))
            .into_iter()
            .flatten()
        {
            if let Some(name) = extract_type_name(*ty, source) {
                visibility.inferred.insert((name, member.into()));
            }
        }
    }
}
