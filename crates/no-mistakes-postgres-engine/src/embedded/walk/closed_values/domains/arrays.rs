use super::derived::{self, Ctx, Vals};
use super::export_trust;
use super::filtered;
use super::rows::rows;
use super::uses::Uses;
use super::{
    unwrap_ts_wrappers, Arc, ArrayExpressionElement, BindingPattern, Declaration, Domains,
    Expression, Program, ScopeVisitor, Statement,
};
use crate::fx::FxHashSet;
use oxc_ast_visit::Visit;
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn collect_domains(&mut self, program: &Program<'_>) {
        if self.head_calls_only {
            return;
        }
        let source = self.source;
        let domains = &mut self.literal_objects.closed.domains;
        let mut candidates = Vec::new();
        let mut uses = Uses::default();
        let mut spreads = Vec::new();
        let mut strings = crate::fx::FxHashSet::default();
        let mut speculative = Vals::default();
        for stmt in &program.body {
            let decl = match stmt {
                Statement::VariableDeclaration(v) => v,
                Statement::ExportDeclaration(e) => {
                    let Declaration::VariableDeclaration(v) = &e.declaration else {
                        continue;
                    };
                    v
                }
                _ => continue,
            };
            if !decl.kind.is_const() {
                continue;
            }
            for item in &decl.declarations {
                let BindingPattern::BindingIdentifier(name) = &item.id else {
                    continue;
                };
                if let Some(Expression::ArrayExpression(array)) =
                    item.init.as_ref().map(unwrap_ts_wrappers)
                {
                    let name = name.name.to_string();
                    if matches!(stmt, Statement::ExportDeclaration(_))
                        && !(domains.trust_exports && export_trust::literal_as_const(item))
                    {
                        domains.exported.insert(name.clone());
                    }
                    let narrow = item.type_annotation.is_none()
                        && item.init.as_ref().is_some_and(|init| {
                            matches!(
                                super::super::relation::unwrap_const_preserving(init),
                                (Expression::ArrayExpression(_), true)
                            )
                        });
                    let mut primitive = true;
                    let mut chains = derived::Chains::default();
                    for (index, element) in array.elements.iter().enumerate() {
                        if let ArrayExpressionElement::SpreadElement(spread) = element {
                            if let Expression::Identifier(source) =
                                unwrap_ts_wrappers(&spread.argument)
                            {
                                uses.safe.insert(source.span.start);
                                if !strings.contains(source.name.as_str()) {
                                    primitive = false;
                                    spreads.push((name.clone(), source.name.to_string()));
                                }
                            } else {
                                primitive = false;
                                derived::note_spread(
                                    &spread.argument,
                                    index,
                                    &mut uses.safe,
                                    &mut chains,
                                );
                            }
                        } else {
                            primitive &= matches!(
                                element.as_expression().map(unwrap_ts_wrappers),
                                Some(Expression::StringLiteral(_))
                            );
                        }
                    }
                    let shared = derived::shared_roots(
                        array,
                        &name,
                        &mut speculative,
                        source,
                        &mut uses.safe,
                        chains,
                    );
                    spreads.extend(shared.pairs);
                    if let Some(why) = shared.failure.filter(|_| derived::has_call_spread(array)) {
                        domains.reasons.insert(name.clone(), why);
                    }

                    if primitive || derived::only_strings(&speculative, &name) {
                        strings.insert(name.clone());
                    }
                    candidates.push((name, array, item.type_annotation.as_deref(), narrow));
                }
            }
        }
        // Key narrowing and find-key aliasing need every write even when no
        // array closes: collect before the empty-candidates early return.
        domains.reassigned = super::assigned::Assigned::collect(program);
        if candidates.is_empty() && !domains.imported.has_lists() {
            return;
        }
        uses.strings = strings;
        filtered::note_reads(program, &uses.strings, &mut uses.safe);
        uses.visit_program(program);
        let unsafe_names = uses.finish(domains, spreads, &speculative);
        let mut vals = domains.imported.list_values();
        let mut derived_sets = FxHashSet::default();
        for candidate in candidates {
            if !unsafe_names.contains(&candidate.0) {
                close(candidate, &mut vals, &mut derived_sets, source, domains);
            }
        }
        domains.filtered = filtered::values(program, &vals, &unsafe_names, source)
            .into_iter()
            .collect();
        domains.values = vals;
    }
}

type Candidate<'a> = (
    String,
    &'a oxc_allocator::Box<'a, oxc_ast::ast::ArrayExpression<'a>>,
    Option<&'a oxc_ast::ast::TSTypeAnnotation<'a>>,
    bool,
);

/// Record one safe const array: evaluate derived spreads statically, or fall back
/// to plain literal rows. An array that cannot close records why, for the message.
fn close(
    (name, array, annotation, narrow): Candidate<'_>,
    vals: &mut Vals,
    derived_sets: &mut FxHashSet<String>,
    source: &str,
    domains: &mut Domains,
) {
    let call = derived::has_call_spread(array);
    // A derived set keeps no stored rows when it is empty, so an array that
    // spreads one builds its rows from the evaluated values instead.
    let derived = call
        || array.elements.iter().any(|element| {
            matches!(element, ArrayExpressionElement::SpreadElement(spread)
                if matches!(unwrap_ts_wrappers(&spread.argument), Expression::Identifier(id)
                    if derived_sets.contains(id.name.as_str())))
        });
    match derived::array_values(array, &Ctx::new(vals, source)) {
        // A spread of a derived set that kept stored rows takes the plain path,
        // which also checks a tuple annotation against them.
        Ok(values) if derived && !call && rows(array, domains).is_some() => {
            vals.insert(name.clone(), values);
        }
        Ok(values) if derived => {
            if let Some(rows) = derived::rows(&values) {
                domains.arrays.insert(name.clone(), Arc::new(rows));
            }
            derived_sets.insert(name.clone());
            vals.insert(name, values);
            return;
        }
        Ok(values) => {
            vals.insert(name.clone(), values);
        }
        Err(why) if call => {
            domains.reasons.entry(name).or_insert(why);
            return;
        }
        Err(_) => {}
    }
    let Some((rows, widened)) = rows(array, domains) else {
        return;
    };
    if annotation.is_some_and(|ty| super::types::matches_tuple(&ty.type_annotation, &rows)) {
        domains
            .widened_fields
            .insert(name.clone(), FxHashSet::default());
    } else if let Some(fields) = widened.filter(|_| narrow) {
        domains.widened_fields.insert(name.clone(), fields);
    }
    domains.arrays.insert(name, Arc::new(rows));
}
