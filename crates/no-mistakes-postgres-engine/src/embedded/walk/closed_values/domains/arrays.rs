mod close;
pub(super) mod consts;
mod objects;
use super::derived::{self, Ctx, Vals};
use super::export_trust;
use super::filtered;
use super::rows::rows;
use super::uses::Uses;
use super::{
    unwrap_ts_wrappers, Arc, ArrayExpressionElement, BindingPattern, Declaration, Domains,
    Expression, Program, ScopeVisitor, Statement,
};
use crate::fx::{FxHashMap, FxHashSet};
use close::close_all;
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
        let mut strings = FxHashSet::default();
        let mut speculative = Vals::default();
        let mut const_strings = FxHashMap::default();
        let mut speculative_objects = FxHashMap::default();
        let import_names = consts::collect_import_names(program);
        let object_shadowed = objects::program_shadows_object(program);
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
                consts::maybe_record_const_string(item, &mut const_strings);
                let BindingPattern::BindingIdentifier(name) = &item.id else {
                    continue;
                };
                let Some(init) = item.init.as_ref().map(unwrap_ts_wrappers) else {
                    continue;
                };
                if let Expression::ObjectExpression(_) = init {
                    if !matches!(stmt, Statement::ExportDeclaration(_)) {
                        let env = objects::ObjectContext {
                            vals: &speculative,
                            strings: &const_strings,
                            imports: &import_names,
                            object_shadowed,
                            source,
                        };
                        objects::maybe_record_const_object(
                            item,
                            env,
                            &mut speculative_objects,
                            &mut uses.safe,
                            &mut spreads,
                        );
                    }
                } else if let Expression::CallExpression(call) = init {
                    let ctx = Ctx::new(&speculative, source)
                        .with_const_strings(&const_strings)
                        .with_const_objects(&speculative_objects)
                        .with_import_names(&import_names)
                        .with_object_shadowed(object_shadowed);
                    let values = match derived::expression_values(init, &ctx) {
                        Ok(values) => values,
                        Err(reason) => {
                            if matches!(unwrap_ts_wrappers(&call.callee),
                                Expression::StaticMemberExpression(m)
                                if matches!(m.property.name.as_str(), "filter" | "map" | "flatMap"))
                            {
                                domains.reasons.insert(name.name.to_string(), reason);
                            }
                            continue;
                        }
                    };
                    let name = name.name.to_string();
                    consts::note_call_reads(
                        init,
                        &name,
                        ctx,
                        &speculative,
                        &mut uses.safe,
                        &mut spreads,
                    );
                    if matches!(stmt, Statement::ExportDeclaration(_)) {
                        domains.exported.insert(name.clone());
                    }
                    speculative.insert(name.clone(), values);
                    candidates.push((name, init, None, false));
                } else if let Expression::ArrayExpression(array) = init {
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
                    let (primitive, chains) = consts::scan_array_elements(
                        array,
                        &name,
                        &strings,
                        &mut uses.safe,
                        &mut spreads,
                    );
                    let c = consts::Consts {
                        strings: &const_strings,
                        objects: &speculative_objects,
                        imports: &import_names,
                        object_shadowed,
                    };
                    let shared = derived::shared_roots(
                        array,
                        &name,
                        &mut speculative,
                        c,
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
                    candidates.push((name, init, item.type_annotation.as_deref(), narrow));
                }
            }
        }
        // Key narrowing and find-key aliasing need every write even when no
        // array closes: collect before the empty-candidates early return.
        domains.reassigned = super::assigned::Assigned::collect(program);
        if candidates.is_empty()
            && filtered::roots(program).next().is_none()
            && import_names.is_empty()
        {
            return;
        }
        uses.strings = strings;
        filtered::note_reads(program, &uses.strings, &mut uses.safe);
        uses.visit_program(program);
        // Capture direct exports before alias propagation also marks private
        // roots whose rows are shared by a later export.
        use oxc_span::GetSpan;
        let mut exports = candidates
            .iter()
            .filter(|(name, ..)| domains.exported.contains(name))
            .map(|(name, init, ..)| (name.clone(), init.span().end))
            .collect();
        let unsafe_names = uses.finish(domains, spreads, &speculative, &mut exports);
        domains.deferred.filtered = super::filters::collect(program, &unsafe_names);
        domains.record_lists = super::records::collect(program, &import_names, &unsafe_names);
        let safe_objects: FxHashMap<_, _> = speculative_objects
            .into_iter()
            .filter(|(k, _)| !unsafe_names.contains(k))
            .collect();
        let vals = close_all(
            program,
            candidates,
            close::CloseInputs {
                unsafe_names: &unsafe_names,
                safe_objects: &safe_objects,
                import_names: &import_names,
                object_shadowed,
                source,
                exports: &exports,
            },
            domains,
        );
        domains.filtered = filtered::values(program, &vals, &unsafe_names, source)
            .into_iter()
            .collect();
        domains.collect_loop_joins(program, source);
        domains.values = vals;
        domains.module_const_strings = const_strings;
        domains.module_const_objects = safe_objects;
        domains.object_global_shadowed = object_shadowed;
    }
}
