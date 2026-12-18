//! Caller-proven SQL heads for a closed local function parameter.
use super::{bindings::Bindings, syntax::Syntax, HeadProof, Span};
use crate::fx::{FxHashMap, FxHashSet};
mod reads;

#[derive(Clone)]
pub(super) struct Function {
    pub parameters: Vec<Span>,
    pub span: Span,
    pub entry_call: Option<Span>,
}

pub(super) struct CallSite {
    pub callee: Span,
    pub call: Span,
    pub arguments: Vec<super::syntax::Head>,
    pub valid: bool,
}

struct Indexes<'a> {
    calls_by_callee: FxHashMap<Span, Vec<&'a CallSite>>,
    executor_reads: FxHashMap<usize, FxHashMap<Span, Span>>,
    declarations: FxHashMap<Span, Option<&'a no_mistakes_ts_facts::module_facts::ModuleBinding>>,
}

pub(super) fn proofs(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    executors: &FxHashSet<Span>,
) -> Vec<(Span, HeadProof)> {
    if executors.is_empty() || syntax.parameter_calls.is_empty() || !syntax.dynamic_refs.is_empty()
    {
        return Vec::new();
    }
    let functions: FxHashMap<Span, (Span, &Function, usize)> = syntax
        .parameter_functions
        .iter()
        .flat_map(|(declaration, function)| {
            function
                .parameters
                .iter()
                .enumerate()
                .map(move |(position, parameter)| (*parameter, (*declaration, function, position)))
        })
        .collect();
    let calls_by_callee: FxHashMap<Span, Vec<&CallSite>> =
        syntax
            .parameter_calls
            .iter()
            .fold(FxHashMap::default(), |mut calls, call| {
                calls.entry(call.callee).or_insert_with(Vec::new).push(call);
                calls
            });
    let indexes = Indexes {
        calls_by_callee,
        executor_reads: reads::executor_parameter_reads(syntax, bindings, executors),
        declarations: bindings.declaration_index(),
    };
    let mut result = Vec::new();
    for call in syntax
        .calls
        .iter()
        .filter(|call| executors.contains(&call.span))
    {
        let head = syntax.effective_head(call, executors);
        let super::syntax::Head::Reference(reference) = head else {
            continue;
        };
        let Some(parameter) = bindings.owner(reference).filter(|owner| !owner.imported) else {
            continue;
        };
        let declaration = (parameter.span.start, parameter.span.end);
        let Some((function_declaration, function, position)) = functions.get(&declaration).copied()
        else {
            continue;
        };
        if let Some(proof) = proof(
            syntax,
            bindings,
            &indexes,
            parameter,
            function_declaration,
            function,
            position,
        ) {
            result.push((call.span, proof));
        }
    }
    result
}

fn proof(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    indexes: &Indexes<'_>,
    parameter: &no_mistakes_ts_facts::module_facts::ModuleBinding,
    function_declaration: Span,
    function: &Function,
    position: usize,
) -> Option<HeadProof> {
    let allowed = indexes.executor_reads.get(&parameter.id)?;
    if function.entry_call.is_none()
        || function
            .entry_call
            .is_some_and(|call| syntax.optional_calls.contains(&call))
        || allowed
            .values()
            .any(|call| Some(*call) != function.entry_call)
    {
        return None;
    }
    if parameter.references.iter().any(|usage| {
        let span = (usage.span.start, usage.span.end);
        usage.runtime
            && (!allowed.contains_key(&span)
                || syntax.assignments.writes.contains_key(&span)
                || syntax.assignments.unsupported_writes.contains(&span))
    }) {
        return None;
    }
    if !bindings.declaration_safe(function_declaration) {
        return None;
    }
    let function_binding = indexes
        .declarations
        .get(&function_declaration)
        .copied()
        .flatten()?;
    if function_binding.imported
        || !function_binding.runtime
        || bindings.exported(function_binding)
        || function_binding.references.iter().any(|usage| {
            let span = (usage.span.start, usage.span.end);
            syntax.assignments.writes.contains_key(&span)
                || syntax.assignments.unsupported_writes.contains(&span)
        })
    {
        return None;
    }
    let mut calls = Vec::new();
    for usage in function_binding
        .references
        .iter()
        .filter(|usage| usage.runtime)
    {
        let span = (usage.span.start, usage.span.end);
        let matching = indexes
            .calls_by_callee
            .get(&span)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let [call] = matching else {
            return None;
        };
        if inside(function.span, call.call) {
            return None;
        }
        calls.push(*call);
    }
    if calls.is_empty() {
        return None;
    }
    let mut missing = false;
    let mut unproven = false;
    for call in calls {
        let Some(argument) = (call.valid && call.arguments.len() == function.parameters.len())
            .then(|| call.arguments.get(position))
            .flatten()
        else {
            unproven = true;
            continue;
        };
        match bindings.proof(*argument, call.call) {
            HeadProof::Literal => {}
            HeadProof::Missing => missing = true,
            HeadProof::Unproven => unproven = true,
        }
    }
    if missing {
        Some(HeadProof::Missing)
    } else if unproven {
        None
    } else {
        Some(HeadProof::Literal)
    }
}

fn inside(outer: Span, inner: Span) -> bool {
    outer.0 <= inner.0 && inner.1 <= outer.1
}

pub(super) type Functions = FxHashMap<Span, Function>;
