use super::super::member_path::MemberPath;

#[derive(Clone, Copy)]
pub(in super::super) enum WriteEffect<'ast> {
    Opaque,
    Invalidates(&'ast str),
    NarrowOther,
}

pub(in super::super) fn classify_write_effect<'ast>(
    path: &MemberPath<'ast>,
    is_first_arg: bool,
    is_array: bool,
    unconditional: bool,
) -> WriteEffect<'ast> {
    if is_first_arg {
        classify_first_arg_write(path)
    } else if is_array {
        classify_array_write(path)
    } else {
        classify_member_write(path, unconditional)
    }
}

fn classify_first_arg_write<'ast>(path: &MemberPath<'ast>) -> WriteEffect<'ast> {
    if !path.has_member() {
        WriteEffect::Opaque
    } else {
        path.first_property()
            .map_or(WriteEffect::Opaque, WriteEffect::Invalidates)
    }
}

fn classify_array_write<'ast>(path: &MemberPath<'ast>) -> WriteEffect<'ast> {
    if path.is_additive_call() {
        WriteEffect::NarrowOther
    } else if path.depth() == 1 {
        WriteEffect::Opaque
    } else {
        path.first_property()
            .map_or(WriteEffect::Opaque, WriteEffect::Invalidates)
    }
}

fn classify_member_write<'ast>(path: &MemberPath<'ast>, unconditional: bool) -> WriteEffect<'ast> {
    if !path.has_member() {
        return WriteEffect::Opaque;
    }
    if path.depth() == 1 {
        return match path.direct_property() {
            Some(prop) if unconditional => WriteEffect::Invalidates(prop),
            Some(_) => WriteEffect::NarrowOther,
            None => WriteEffect::Opaque,
        };
    }
    let Some(root) = path.first_property() else {
        return WriteEffect::Opaque;
    };
    if root == "test"
        && path.depth() == 2
        && path.last_property().is_some_and(|leaf| leaf != "retry")
    {
        WriteEffect::NarrowOther
    } else if unconditional {
        WriteEffect::Invalidates(root)
    } else {
        WriteEffect::NarrowOther
    }
}
