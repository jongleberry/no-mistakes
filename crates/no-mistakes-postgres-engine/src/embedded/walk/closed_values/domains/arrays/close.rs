use super::{
    derived, rows, unwrap_ts_wrappers, Arc, ArrayExpressionElement, Ctx, Domains, Expression,
    FxHashSet, Vals,
};
type Candidate<'a> = (
    String,
    &'a Expression<'a>,
    Option<&'a oxc_ast::ast::TSTypeAnnotation<'a>>,
    bool,
);

/// Record one safe const array: evaluate derived spreads statically, or fall back
/// to plain literal rows. An array that cannot close records why, for the message.
pub(super) fn close(
    (name, init, annotation, narrow): Candidate<'_>,
    vals: &mut Vals,
    consts: super::consts::Consts<'_>,
    derived_sets: &mut FxHashSet<String>,
    source: &str,
    domains: &mut Domains,
    exports: &crate::fx::FxHashMap<String, u32>,
) {
    let array = match init {
        Expression::ArrayExpression(a) => Some(a),
        _ => None,
    };
    let call = array.is_none_or(|a| derived::has_call_spread(a));
    // A derived set keeps no stored rows when it is empty, so an array that
    // spreads one builds its rows from the evaluated values instead.
    let derived = call
        || array.is_some_and(|array| {
            array.elements.iter().any(|element| {
                matches!(element, ArrayExpressionElement::SpreadElement(spread)
                if matches!(unwrap_ts_wrappers(&spread.argument), Expression::Identifier(id)
                    if derived_sets.contains(id.name.as_str())))
            })
        });
    let ctx = Ctx::new(vals, source)
        .with_const_strings(consts.strings)
        .with_import_names(consts.imports);
    let evaluated = derived::expression_values(init, &ctx);
    if let Some(root) = check_projections(ctx, domains, exports) {
        domains.reasons.insert(
            name,
            format!("{root} may have changed through an export before the projection"),
        );
        return;
    }
    let mut fallback_rows = None;
    match evaluated {
        // A spread of a derived set that kept stored rows takes the plain path,
        // which also checks a tuple annotation against them.
        Ok(values) if derived && !call && array.and_then(|a| rows(a, domains)).is_some() => {
            vals.insert(name.clone(), values);
        }
        Ok(values) if derived => {
            if let Some(rows) = derived::rows(&values, Some(name.clone())) {
                domains.arrays.insert(name.clone(), Arc::new(rows));
            }
            derived_sets.insert(name.clone());
            vals.insert(name, values);
            return;
        }
        Ok(values) => {
            fallback_rows = derived::rows(&values, Some(name.clone()));
            vals.insert(name.clone(), values);
        }
        Err(why) if call => {
            domains.reasons.entry(name).or_insert(why);
            return;
        }
        Err(_) => {}
    }
    let Some((rows, widened)) = array.and_then(|a| rows(a, domains)) else {
        if let Some(rows) = fallback_rows {
            domains.arrays.insert(name, Arc::new(rows));
        }
        return;
    };
    if annotation.is_some_and(|ty| super::super::types::matches_tuple(&ty.type_annotation, &rows)) {
        domains
            .widened_fields
            .insert(name.clone(), FxHashSet::default());
    } else if let Some(fields) = widened.filter(|_| narrow) {
        domains.widened_fields.insert(name.clone(), fields);
    }
    domains.arrays.insert(name, Arc::new(rows));
}

pub(super) fn check_projections(
    ctx: Ctx<'_>,
    domains: &mut Domains,
    exports: &crate::fx::FxHashMap<String, u32>,
) -> Option<String> {
    // Earlier pure spreads can precede another read even in this initializer.
    // Remove only calls the evaluator completed, leaving unknown effects intact.
    let ends = ctx.take_projection_ends();
    for end in &ends {
        domains.reassigned.effects.remove(end);
    }
    // Primitive copies stop aliasing the source but still depend on its
    // values at the read. Report the first affected receiver in source order.
    // A call ending at the initializer boundary built the array itself.
    let effects = &domains.reassigned.effects;
    let stale = ctx
        .receiver_reads()
        .filter(|(read, root)| {
            exports.get(root).is_some_and(|end| {
                effects
                    .range(..*read)
                    .next_back()
                    .is_some_and(|at| at > end)
            })
        })
        .min_by_key(|(read, _)| *read);
    // A stale receiver can select a different callback branch at runtime.
    // Keep the calls as possible mutations of later exports in that case.
    if stale.is_some() {
        domains.reassigned.effects.extend(ends);
    }
    stale.map(|(_, root)| root)
}
