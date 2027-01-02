//! One field of a fresh record, reached at a confirmed executor after suffix appends.
use super::{Bindings, Span, Summary, Syntax};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::{ast::property_key_name, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

#[derive(Default)]
pub(in crate::query_annotation::heads) struct Fields {
    pub reads: FxHashMap<Span, (String, Span, Span)>,
    returns: FxHashMap<Span, Vec<(String, Span)>>,
}

impl Fields {
    pub(in crate::query_annotation::heads) fn references(&self) -> impl Iterator<Item = Span> + '_ {
        self.reads
            .values()
            .map(|read| read.1)
            .chain(self.returns.values().flatten().map(|field| field.1))
    }

    pub(super) fn record(
        &mut self,
        declaration: Span,
        object: &ObjectExpression<'_>,
    ) -> Option<()> {
        let mut names = FxHashSet::default();
        let mut fields = Vec::new();
        for entry in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = entry else {
                return None;
            };
            if property.key.is_computed() {
                return None;
            }
            let name = property_key_name(&property.key)?;
            if name == "__proto__" || !names.insert(name.clone()) {
                return None;
            }
            if let Expression::Identifier(id) = unwrap_ts_wrappers(&property.value) {
                fields.push((name.to_string(), (id.span.start, id.span.end)));
            }
        }
        if !fields.is_empty() {
            self.returns.insert(declaration, fields);
        }
        Some(())
    }
}

pub(super) fn proof(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    call: &super::super::syntax::Call,
) -> Option<Summary> {
    let super::super::syntax::Head::Reference(reference) = call.head else {
        return None;
    };
    if !syntax.confirmed_builder_reads.contains(&reference) || !syntax.dynamic_refs.is_empty() {
        return None;
    }
    let result = bindings.owner(reference)?;
    let declaration = (result.span.start, result.span.end);
    let (key, callee, init) = syntax.fields.reads.get(&declaration)?;
    if init.1 >= call.span.0
        || syntax.repeated_calls.contains(init)
        || !bindings.declaration_safe(declaration)
        || bindings.exported(result)
    {
        return None;
    }
    let Some(caller_appended) = single_read_or_trusted_appends(syntax, result, reference) else {
        return None;
    };
    let helper = bindings.owner(*callee).filter(|owner| !owner.imported)?;
    let helper_span = super::source::stable_declaration(syntax, bindings, helper)?;
    let (_, field) = syntax
        .fields
        .returns
        .get(&helper_span)?
        .iter()
        .find(|(name, _)| name == key)?;
    let local = bindings.owner(*field).filter(|owner| !owner.imported)?;
    let root = (local.span.start, local.span.end);
    if root.1 >= field.0 || !bindings.declaration_safe(root) {
        return None;
    }
    let Some(local_appended) = single_read_or_trusted_appends(syntax, local, *field) else {
        return None;
    };
    let head = *syntax.constants.get(&root)?;
    // A trusted append preserves a complete leading comment, but an
    // incomplete prefix cannot prove that the final annotation is missing.
    let proof = match head {
        super::super::syntax::Head::AppendPrefixTag => super::HeadProof::Literal,
        _ => head.proof(caller_appended || local_appended),
    };
    if !head.tagged()
        || proof == super::HeadProof::Unproven
        || (head.appended() && proof != super::HeadProof::Literal)
    {
        return None;
    }
    let tag = *syntax.append_tags.get(&root)?;
    let owner = bindings.owner(tag)?;
    (owner.imported && bindings.trusted_import(owner.id)).then_some(Summary::Builder { proof, tag })
}

fn single_read_or_trusted_appends(
    syntax: &Syntax,
    owner: &no_mistakes_ts_facts::module_facts::ModuleBinding,
    wanted: Span,
) -> Option<bool> {
    let declaration = (owner.span.start, owner.span.end);
    let context = syntax.contexts.get(&declaration);
    let mut reads = 0;
    let mut appended = false;
    for usage in &owner.references {
        let span = (usage.span.start, usage.span.end);
        if !usage.runtime
            || syntax.contexts.get(&span) != context
            || syntax.assignments.writes.contains_key(&span)
            || syntax.assignments.unsupported_writes.contains(&span)
        {
            return None;
        }
        if span == wanted {
            reads += 1;
            continue;
        }
        if syntax.repeated_append_refs.contains(&span)
            || !(syntax.discarded_appends.contains(&span)
                || syntax.prefix_discarded_appends.contains(&span))
        {
            return None;
        }
        appended = true;
    }
    (reads == 1).then_some(appended)
}
