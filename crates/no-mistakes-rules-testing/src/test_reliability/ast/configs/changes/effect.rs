use super::super::choices::Choice;
use super::super::member_path::{MemberPath, WriteGuard};

#[derive(Clone, Copy)]
pub(in super::super) enum WriteEffect<'ast> {
    Opaque,
    ArraySpread,
    Invalidates(&'ast str),
    GuardedInvalidates(&'ast str, Choice<'ast>),
    NarrowOther,
}

pub(in super::super) fn classify_write_effect<'ast>(
    path: &MemberPath<'ast>,
    is_first_arg: bool,
    is_array: bool,
    plain_target: bool,
    guard: WriteGuard<'ast>,
) -> WriteEffect<'ast> {
    if path.touches_prototype() || (!is_array && !plain_target) {
        return WriteEffect::Opaque;
    }
    if is_first_arg {
        classify_first_arg_write(path)
    } else if is_array {
        classify_array_write(path)
    } else {
        classify_member_write(path, guard)
    }
}

fn is_relevant_config_key(prop: &str) -> bool {
    matches!(
        prop,
        "retries" | "retry" | "mode" | "workers" | "fullyParallel" | "test" | "projects" | "name"
    )
}

fn classify_first_arg_write<'ast>(path: &MemberPath<'ast>) -> WriteEffect<'ast> {
    if !path.has_member() {
        WriteEffect::Opaque
    } else {
        match path.first_property() {
            Some(prop) if is_relevant_config_key(prop) => WriteEffect::Invalidates(prop),
            Some(_) => WriteEffect::NarrowOther,
            None => WriteEffect::Opaque,
        }
    }
}

fn classify_array_write<'ast>(path: &MemberPath<'ast>) -> WriteEffect<'ast> {
    if path.is_additive_call() {
        WriteEffect::NarrowOther
    } else if path.depth() == 1 {
        WriteEffect::Opaque
    } else {
        match path.first_property() {
            Some(prop) if is_relevant_config_key(prop) => WriteEffect::Invalidates(prop),
            Some(_) => WriteEffect::NarrowOther,
            None => WriteEffect::Opaque,
        }
    }
}

fn invalidate_with_guard<'ast>(prop: &'ast str, guard: WriteGuard<'ast>) -> WriteEffect<'ast> {
    if !is_relevant_config_key(prop) {
        return WriteEffect::NarrowOther;
    }
    match guard {
        WriteGuard::Unconditional | WriteGuard::Complex => WriteEffect::Invalidates(prop),
        WriteGuard::Guarded(choice) => WriteEffect::GuardedInvalidates(prop, choice),
    }
}

fn classify_member_write<'ast>(
    path: &MemberPath<'ast>,
    guard: WriteGuard<'ast>,
) -> WriteEffect<'ast> {
    if !path.has_member() {
        return WriteEffect::Opaque;
    }
    if path.depth() == 1 {
        return match path.direct_property() {
            Some(prop) => invalidate_with_guard(prop, guard),
            None => WriteEffect::Opaque,
        };
    }
    let Some(root) = path.first_property() else {
        return WriteEffect::Opaque;
    };
    if root == "test"
        && path.depth() == 2
        && path
            .last_property()
            .is_some_and(|leaf| !matches!(leaf, "retry" | "projects" | "name"))
    {
        WriteEffect::NarrowOther
    } else {
        invalidate_with_guard(root, guard)
    }
}
