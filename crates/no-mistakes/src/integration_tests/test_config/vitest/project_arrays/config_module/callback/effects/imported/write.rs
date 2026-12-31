use super::{array, objects, shared, Ctx, ObjectExpression, Options};

#[derive(Clone)]
pub(super) enum Change {
    Push(Vec<String>),
    Replace(Vec<String>),
    Set(usize, String),
}

/// Match the original literal in this module, so aliases share a write and
/// unrelated lists with the same patterns stay independent.
#[derive(Clone)]
pub(in super::super::super) struct Write {
    pub(super) target: u32,
    pub(super) change: Change,
}

impl Write {
    pub(in super::super::super) fn apply(
        &self,
        object: &ObjectExpression<'_>,
        ctx: &Ctx<'_, '_>,
        options: &mut Options,
    ) {
        let test = shared::property_expression_deep(object, "test", &ctx.bindings)
            .and_then(|value| objects::expression_object(value, &ctx.bindings))
            .unwrap_or(object);
        if let Change::Replace(values) = &self.change {
            if test.span.start == self.target {
                options.include = Some(values.clone());
            }
            return;
        }
        let list = shared::property_expression_deep(test, "include", &ctx.bindings)
            .and_then(|value| array(value, ctx));
        if list != Some(self.target) {
            return;
        }
        let include = options.include.get_or_insert_default();
        match &self.change {
            Change::Push(values) => include.extend_from_slice(values),
            Change::Set(index, value) => match include.get_mut(*index) {
                Some(old) => old.clone_from(value),
                None => include.push(value.clone()),
            },
            Change::Replace(_) => {}
        }
    }
}
