use super::super::helpers::is_object_proto_key;
use super::{ExprValue, ABSENT_MEMBER, COMPUTED_ERR, KEY_HOOK, OPTIONAL_CONTAINER};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::test_flow::evaluate) enum Execution {
    #[default]
    Certain,
    MayNotRun,
}

impl Execution {
    pub(in crate::test_flow::evaluate) fn on_absent_member<
        T: super::super::helpers::HelperValue,
    >(
        self,
    ) -> Result<T, &'static str> {
        match self {
            Self::Certain => Err(ABSENT_MEMBER),
            Self::MayNotRun => Ok(T::unknown()),
        }
    }
}

pub(in crate::test_flow::evaluate) fn eval_chain_computed_value<T: ExprValue>(
    ov: &T,
    kv: &T,
    optional: bool,
    execution: Execution,
) -> Result<T, &'static str> {
    let name = kv.as_prim().and_then(|p| p.key_string()).ok_or(KEY_HOOK)?;
    if ov.is_absent() {
        return execution.on_absent_member();
    }
    let rec = ov.as_record().ok_or(COMPUTED_ERR)?;
    if rec.any(T::carries) {
        return Err(OPTIONAL_CONTAINER);
    }
    if rec.is_escaped() {
        return Err(COMPUTED_ERR);
    }
    match rec.get(&name) {
        Some(val) => Ok(val),
        None if !optional => Err(COMPUTED_ERR),
        None if is_object_proto_key(&name) => Ok(T::unknown()),
        None => Ok(T::absent()),
    }
}

pub(in crate::test_flow::evaluate) fn is_missing_plain_field<
    T: super::super::helpers::HelperValue,
>(
    rec: &super::super::helpers::Record<T>,
    name: &str,
) -> bool {
    !rec.is_escaped() && !rec.any(T::carries) && !is_object_proto_key(name)
}
