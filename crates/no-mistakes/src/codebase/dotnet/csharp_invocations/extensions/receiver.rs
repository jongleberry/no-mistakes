use super::super::overload::exact_argument;
use super::super::resolve_helpers::{lookup_local, lookup_member_local};
use super::super::types::{
    ArgumentValue, CSharpCallKind, CSharpCallableDecl, CSharpFileInvocations, CSharpInvocation,
    CSharpLocalBinding, CSharpLocalKind,
};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use std::cell::OnceCell;

pub(super) struct Bindings<'a> {
    invs: &'a CSharpFileInvocations,
    locals: OnceCell<ScopedBindingIndex<'a, CSharpLocalBinding>>,
}

impl<'a> Bindings<'a> {
    pub(super) fn new(invs: &'a CSharpFileInvocations) -> Self {
        Self {
            invs,
            locals: OnceCell::new(),
        }
    }

    fn value_type(&self, call: &CSharpInvocation, ident: &str, member: bool) -> Option<&'a str> {
        let invs = self.invs;
        let index = self.locals.get_or_init(|| {
            ScopedBindingIndex::build(&invs.locals, |b| Some((b.block_id, b.name.as_str())))
        });
        let binding = if member {
            lookup_member_local(invs, index, call.block_id, ident)
        } else {
            lookup_local(invs, index, call.block_id, ident, call.start_byte)
        }?;
        match &binding.kind {
            CSharpLocalKind::Value { type_name } => type_name.as_deref(),
            _ => None,
        }
    }

    pub(super) fn known_receiver(&self, call: &'a CSharpInvocation) -> Option<&'a str> {
        let CSharpCallKind::Member {
            receiver_chain,
            receiver_created_type,
            literal_type,
            is_this,
            ..
        } = &call.kind
        else {
            return None;
        };
        if *is_this && receiver_chain.is_empty() {
            call.owner_type.as_deref()
        } else if let [ident] = receiver_chain.as_slice() {
            self.value_type(call, ident, *is_this)
        } else {
            receiver_created_type.as_deref().or(*literal_type)
        }
    }

    // Arity alone cannot prove an overload is applicable. Leave conversions
    // and unknown expressions to the compiler and keep the possible caller.
    pub(super) fn arguments_match(
        &self,
        call: &CSharpInvocation,
        decl: &CSharpCallableDecl,
    ) -> bool {
        call.arguments.iter().enumerate().all(|(i, arg)| {
            let ty = match &arg.value {
                ArgumentValue::Exact(ty) => Some(*ty),
                ArgumentValue::Binding(name) => self.value_type(call, name, false),
                ArgumentValue::Unknown => None,
            };
            ty.is_some_and(|ty| exact_argument(decl, i, arg, ty))
        })
    }
}
