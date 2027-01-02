//! Typed replacement proof for writes to a parameter's properties.
use super::super::ScopeVisitor;
use super::Context;
use crate::embedded::receiver_types::{MethodCall, Parameters, Requirement};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

#[derive(Clone)]
pub(super) enum ReplacementProof {
    Executor,
    Typed {
        start: u32,
        path: Vec<String>,
    },
    Invoke {
        start: u32,
        path: Vec<String>,
        awaited: bool,
    },
    MethodInvoke {
        start: u32,
        path: Vec<String>,
        method: MethodCall,
        awaited: bool,
    },
}

#[derive(Clone)]
pub(in crate::embedded::walk) struct Replacement {
    parent: Vec<String>,
    key: Option<String>,
    context: Context,
    proof: Option<ReplacementProof>,
    proof_offset: u32,
}

impl Replacement {
    pub(super) fn new(
        parent: Vec<String>,
        key: Option<String>,
        context: Context,
        proof: Option<ReplacementProof>,
        proof_offset: u32,
    ) -> Self {
        Self {
            parent,
            key,
            context,
            proof,
            proof_offset,
        }
    }
    pub(super) fn reaches(&self, path: &[String], read: &Context, fresh: bool) -> bool {
        let Some(child) = path
            .strip_prefix(self.parent.as_slice())
            .and_then(|rest| rest.first())
        else {
            return false;
        };
        if self.key.as_ref().is_some_and(|key| key != child) {
            return false;
        }
        let write = &self.context;
        // A deferred body or another iteration may observe a later write.
        // Only a shared loop can carry the write back to this particular call.
        // A new argument owns its top-level properties for one invocation.
        // Objects inside it may still be shared across invocations.
        let (left, right) = if fresh && self.parent.is_empty() {
            (write.local_loop, read.local_loop)
        } else {
            (write.execution_loop, read.execution_loop)
        };
        if left.is_some() && left == right {
            return true;
        }
        (write.event <= read.event || write.function != read.function)
            && !write
                .branches
                .iter()
                .any(|&(owner, id, arm)| read.branches.contains(&(owner, id, !arm)))
    }
    fn suffix(&self, path: &[String]) -> Option<Vec<String>> {
        let rest = path.strip_prefix(self.parent.as_slice())?;
        let key = self.key.as_ref()?;
        (rest.first() == Some(key)).then(|| rest[1..].to_vec())
    }
    pub(super) fn provable(&self, path: &[String]) -> bool {
        self.proof.is_some() && self.suffix(path).is_some()
    }
    pub(super) fn proof_key(&self) -> u32 {
        self.proof_offset
    }
    pub(super) fn event(&self) -> u32 {
        self.context.event
    }
    pub(super) fn requirement(
        &self,
        parameters: &Parameters,
        path: &[String],
        template: &Requirement,
    ) -> Option<Option<Requirement>> {
        let suffix = self.suffix(path)?;
        let mut requirement = match self.proof.as_ref()? {
            ReplacementProof::Executor => return Some(None),
            ReplacementProof::Typed { start, path } => {
                parameters.replacement_requirement(*start, path.clone(), suffix)?
            }
            ReplacementProof::Invoke {
                start,
                path,
                awaited,
            } => parameters.invocation_requirement(*start, path.clone(), *awaited, None, suffix)?,
            ReplacementProof::MethodInvoke {
                start,
                path,
                method,
                awaited,
            } => parameters.invocation_requirement(
                *start,
                path.clone(),
                *awaited,
                Some(method),
                suffix,
            )?,
        };
        requirement.reason = template.reason;
        requirement.absent_ok = template.absent_ok;
        requirement.configured_executor_key = template.configured_executor_key;
        Some(Some(requirement))
    }
}

fn unasserted<'a, 'e>(value: &'e Expression<'a>) -> &'e Expression<'a> {
    match value {
        Expression::ParenthesizedExpression(inner) => unasserted(&inner.expression),
        Expression::TSInstantiationExpression(inner) => unasserted(&inner.expression),
        other => other,
    }
}

impl ScopeVisitor<'_> {
    fn replacement_value_proof(&self, value: &Expression<'_>) -> Option<ReplacementProof> {
        let (start, path) = self.parameter_path(value)?;
        self.scoped
            .parameters
            .contains(start)
            .then_some(ReplacementProof::Typed { start, path })
    }
    fn replacement_call_proof(
        &self,
        value: &Expression<'_>,
        awaited: bool,
    ) -> Option<ReplacementProof> {
        let Expression::CallExpression(call) = unasserted(value) else {
            return None;
        };
        if call.optional {
            return None;
        }
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(_) => {
                let (start, path) = self.parameter_path(&call.callee)?;
                self.scoped
                    .parameters
                    .contains(start)
                    .then_some(ReplacementProof::Invoke {
                        start,
                        path,
                        awaited,
                    })
            }
            Expression::StaticMemberExpression(member) if !member.optional => {
                let (start, path) = self.parameter_path(&member.object)?;
                self.scoped.parameters.contains(start).then_some({
                    ReplacementProof::MethodInvoke {
                        start,
                        path,
                        method: MethodCall::new(member.property.name.as_str(), call),
                        awaited,
                    }
                })
            }
            _ => None,
        }
    }
    pub(super) fn replacement_proof(&self, value: &Expression<'_>) -> Option<ReplacementProof> {
        if self.present_choice_arm(value) {
            return Some(ReplacementProof::Executor);
        }
        match unasserted(value) {
            Expression::AwaitExpression(awaited) => {
                self.replacement_call_proof(&awaited.argument, true)
            }
            Expression::CallExpression(_) => self.replacement_call_proof(value, false),
            value => self.replacement_value_proof(value),
        }
    }
}
