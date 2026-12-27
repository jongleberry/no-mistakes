//! Destructured object-pattern properties recorded into the holder table.

use super::holder_arms::Destructured;
use super::read_source::ReadSource;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use crate::embedded::walk::ScopeVisitor;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

/// The frame a destructured binding's record belongs in: the innermost for a
/// `let` or `const`, and for a `var` the function frame owning the binding —
/// exactly as a plain-var assignment resolves it — since a nested block's
/// frame pops away with everything written into it.
pub(in crate::embedded::walk) fn owning_scope(
    visitor: &ScopeVisitor<'_>,
    name: &str,
    hoisted: bool,
) -> usize {
    let innermost = visitor.scopes.len().saturating_sub(1);
    if !hoisted {
        return innermost;
    }
    visitor
        .scopes
        .iter()
        .rposition(|scope| scope.contains_key(name))
        .unwrap_or(innermost)
}

/// The inline literal's simple keyed values indexed once: `{ inner: copy } =
/// { inner }` shares the object behind whatever the property selects exactly
/// as copying does, and a repeated property reads its last definition.
fn inline_values<'e>(init: &'e Expression<'e>) -> FxHashMap<String, &'e Expression<'e>> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) else {
        return FxHashMap::default();
    };
    object
        .properties
        .iter()
        .filter_map(|property| {
            let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            no_mistakes_ts_facts::ast::property_key_name(&property.key)
                .map(|key| (key.to_string(), &property.value))
        })
        .collect()
}

/// Each destructured property of an object pattern records what it holds, so
/// `const { filter } = options` settles exactly as the object would.
pub(in crate::embedded::walk) fn note_destructured(
    visitor: &mut ScopeVisitor<'_>,
    pattern: &oxc_ast::ast::ObjectPattern<'_>,
    init: &Expression<'_>,
    hoisted: bool,
) {
    // The destructuring read copies values out exactly as a copy does — the
    // records it writes are what track the sharing — so it must not poison
    // what the source holds. The sources inside an inline literal initializer
    // are the same kind of read a container copy makes: the alias edges are
    // what track the sharing, so the references must not poison either.
    super::holder_copy::for_each_shared_source(init, &mut |source| {
        if !super::holders::import_referenced(visitor, source.name.as_str())
            && visitor
                .literal_objects
                .holder(&visitor.scopes, source.name.as_str())
                .is_some()
        {
            visitor.literal_objects.read_spans.push(source.span.start);
        }
    });
    // A default evaluates when its property is undefined, before the
    // properties after it read: one that writes reorders what every sibling
    // captures, exactly as a writey object literal does for its own readers.
    // Nothing the pattern binds is proven then.
    // Writes in the initializer's own evaluation reorder what it reads
    // exactly as writes in the pattern do: a property value read after the
    // write is not what the pre-evaluation classification saw.
    let writey = super::pattern_writes::pattern_writey(pattern, visitor)
        || super::pattern_writes::contains_mutation(init, visitor);
    // The source resolves once for every binding the pattern reads: the
    // destructuring evaluates the initializer once, so no binding's record
    // may change what a sibling reads — and the indexing rule bars the
    // per-binding reclassification either way.
    let source = ReadSource::resolve(visitor, init);
    let inline = inline_values(init);
    for property in &pattern.properties {
        let simple = match &property.value {
            oxc_ast::ast::BindingPattern::BindingIdentifier(local) => {
                no_mistakes_ts_facts::ast::property_key_name(&property.key).map(|key| (local, key))
            }
            _ => None,
        };
        // A position the classification cannot read — a default, a nested
        // pattern, a computed key — rebinds its names exactly as the plain
        // positions do, so what they held is unproven rather than intact.
        let Some((local, key)) = simple else {
            crate::embedded::walk::resolve::for_each_bound_name(&property.value, &mut |name| {
                invalidate_rebound(visitor, name, hoisted);
            });
            continue;
        };
        let target = owning_scope(visitor, local.name.as_str(), hoisted);
        if writey {
            visitor.literal_objects.note_holder(
                target,
                local.name.as_str(),
                crate::embedded::walk::const_literals::Holder::Unreadable,
            );
            continue;
        }
        match source.read(key.as_ref()) {
            Destructured::Classified(holder) => {
                // A destructured object or array is the one object behind the
                // source's property, not a copy of it: a mutation reaching the
                // source reaches what the local shares. Scalars copy by value
                // and need no edge.
                if matches!(
                    holder,
                    Holder::Arg(SiteArg::Object(_))
                        | Holder::Arg(SiteArg::OpenObject(_))
                        | Holder::Arg(SiteArg::Array(_))
                ) {
                    // Every bare identifier whose object the property read
                    // shares: the whole-identifier initializer, or whatever
                    // the inline literal's matching property selects — a
                    // conditional or logical selection shares exactly as a
                    // bare one does, at any depth.
                    let shared = match unwrap_ts_wrappers(init) {
                        Expression::Identifier(_) => Some(init),
                        _ => inline.get(key.as_ref()).copied(),
                    };
                    // An imported or untracked name is completion-owned, never
                    // a local sharing participant: edging to one chains every
                    // holder of the shared fragment together.
                    if let Some(shared) = shared {
                        super::holder_copy::for_each_shared_source(shared, &mut |source| {
                            if !super::holders::import_referenced(visitor, source.name.as_str())
                                && visitor
                                    .literal_objects
                                    .holder(&visitor.scopes, source.name.as_str())
                                    .is_some()
                            {
                                visitor.literal_objects.push_holder_alias(
                                    &visitor.scopes,
                                    local.name.as_str(),
                                    source.name.as_str(),
                                );
                            }
                        });
                    }
                }
                visitor
                    .literal_objects
                    .note_holder(target, local.name.as_str(), holder);
            }
            // A plain replacement is the end of the fragment exactly as a
            // plain assignment is: the value is proven plain, so the use
            // settles silent rather than unresolved.
            Destructured::Plain => {
                visitor
                    .literal_objects
                    .forget_holder(target, local.name.as_str());
            }
            // A replacement that cannot be judged leaves what the binding
            // held unproven — but only a replacement has anything to
            // invalidate: a first-time destructuring of an unjudgeable source
            // holds an opaque value, exactly as any opaque input does.
            Destructured::Unproven => invalidate_rebound(visitor, local.name.as_str(), hoisted),
        }
    }
    // A rest binding lives outside the properties, but rebinds its names
    // exactly as they do: what one held is unproven after the replacement.
    if let Some(rest) = &pattern.rest {
        crate::embedded::walk::resolve::for_each_bound_name(&rest.argument, &mut |name| {
            invalidate_rebound(visitor, name, hoisted);
        });
    }
}

/// What a rebind through an unreadable pattern position leaves: unproven
/// when the binding held anything — a first-time binding of one holds an
/// opaque value, exactly as any opaque input does.
fn invalidate_rebound(visitor: &mut ScopeVisitor<'_>, name: &str, hoisted: bool) {
    if visitor
        .literal_objects
        .holder(&visitor.scopes, name)
        .is_some()
    {
        let target = owning_scope(visitor, name, hoisted);
        visitor.literal_objects.note_holder(
            target,
            name,
            crate::embedded::walk::const_literals::Holder::Unreadable,
        );
    }
}
