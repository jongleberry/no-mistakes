use super::{walk_expr, TfAddr};
use hcl::template::{Directive, Element, Template};

pub(super) fn walk_template(
    template: &Template,
    sink: &mut Vec<(TfAddr, Option<String>)>,
    bound: &[&str],
) {
    for element in template.elements() {
        match element {
            Element::Interpolation(interpolation) => walk_expr(&interpolation.expr, sink, bound),
            Element::Directive(directive) => walk_directive(directive, sink, bound),
            Element::Literal(_) => {}
        }
    }
}

fn walk_directive(directive: &Directive, sink: &mut Vec<(TfAddr, Option<String>)>, bound: &[&str]) {
    match directive {
        Directive::If(if_directive) => {
            walk_expr(&if_directive.cond_expr, sink, bound);
            walk_template(&if_directive.true_template, sink, bound);
            if let Some(false_template) = &if_directive.false_template {
                walk_template(false_template, sink, bound);
            }
        }
        Directive::For(for_directive) => {
            walk_expr(&for_directive.collection_expr, sink, bound);
            let mut inner = bound.to_vec();
            inner.push(for_directive.value_var.as_str());
            if let Some(key_var) = &for_directive.key_var {
                inner.push(key_var.as_str());
            }
            walk_template(&for_directive.template, sink, &inner);
        }
    }
}
